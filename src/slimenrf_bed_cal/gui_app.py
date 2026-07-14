from __future__ import annotations

import secrets
from collections.abc import AsyncGenerator
from contextlib import asynccontextmanager
from pathlib import Path
from typing import Annotated, NoReturn, final, override

from fastapi import Depends, FastAPI, Header, HTTPException, Request, status
from fastapi.exceptions import RequestValidationError
from fastapi.responses import HTMLResponse, JSONResponse, Response
from fastapi.staticfiles import StaticFiles
from starlette.middleware.base import BaseHTTPMiddleware, RequestResponseEndpoint

from slimenrf_bed_cal.app_config import ConfigFileError, ConfigSelectionError
from slimenrf_bed_cal.gui_config import delete_printer_request, load_printer_views, save_printer_request
from slimenrf_bed_cal.gui_models import (
    BootstrapResponse,
    CalibrationForm,
    PrinterDeleteRequest,
    PrinterSaveRequest,
    PrinterView,
    RunSnapshot,
    StartRunRequest,
)
from slimenrf_bed_cal.gui_tasks import GuiRunManager, RunBusyError, RunNotActiveError

SESSION_HEADER = "X-Slime-Cal-Token"
SESSION_TEMPLATE_MARKER = "__LOCAL_SESSION_VALUE__"


@final
class SecurityHeadersMiddleware(BaseHTTPMiddleware):
    @override
    async def dispatch(self, request: Request, call_next: RequestResponseEndpoint) -> Response:
        response = await call_next(request)
        response.headers["Content-Security-Policy"] = (
            "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self'; "
            "connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'"
        )
        response.headers["X-Content-Type-Options"] = "nosniff"
        response.headers["Referrer-Policy"] = "no-referrer"
        response.headers["Cross-Origin-Opener-Policy"] = "same-origin"
        if request.url.path == "/" or request.url.path.startswith("/api/"):
            response.headers["Cache-Control"] = "no-store"
        return response


def create_gui_app(config_path: Path) -> FastAPI:
    session_token = secrets.token_urlsafe(32)
    run_manager = GuiRunManager(config_path)
    static_path = Path(__file__).with_name("static")
    index_template = static_path.joinpath("index.html").read_text(encoding="utf-8")

    def require_session(x_slime_cal_token: Annotated[str | None, Header(alias=SESSION_HEADER)] = None) -> None:
        if x_slime_cal_token is None or not secrets.compare_digest(x_slime_cal_token, session_token):
            raise HTTPException(status.HTTP_403_FORBIDDEN, "invalid local GUI session")

    session_dependency = Depends(require_session)

    @asynccontextmanager
    async def lifespan(_: FastAPI) -> AsyncGenerator[None]:
        yield
        run_manager.shutdown()

    app = FastAPI(
        title="SlimeNRF Bed Calibrator GUI",
        docs_url=None,
        redoc_url=None,
        openapi_url=None,
        lifespan=lifespan,
    )
    app.add_middleware(SecurityHeadersMiddleware)
    app.mount("/static", StaticFiles(directory=static_path), name="static")

    def request_validation_error(_request: Request, _error: Exception) -> JSONResponse:
        return JSONResponse(
            status_code=status.HTTP_422_UNPROCESSABLE_CONTENT,
            content={"detail": "请求参数无效, 请检查填写内容"},
        )

    app.add_exception_handler(RequestValidationError, request_validation_error)

    def index() -> str:
        return index_template.replace(SESSION_TEMPLATE_MARKER, session_token)

    def bootstrap() -> BootstrapResponse:
        try:
            printers = load_printer_views(config_path)
        except (ConfigFileError, ConfigSelectionError) as exc:
            _raise_http_error(status.HTTP_400_BAD_REQUEST, exc)
        return BootstrapResponse(
            config_path=str(config_path),
            printers=printers,
            defaults=CalibrationForm(),
            run=run_manager.snapshot(),
        )

    def save_printer(payload: PrinterSaveRequest) -> tuple[PrinterView, ...]:
        try:
            return save_printer_request(config_path, payload)
        except (ConfigFileError, ConfigSelectionError) as exc:
            _raise_http_error(status.HTTP_400_BAD_REQUEST, exc)

    def delete_printer(payload: PrinterDeleteRequest) -> tuple[PrinterView, ...]:
        try:
            return delete_printer_request(config_path, payload.selector)
        except (ConfigFileError, ConfigSelectionError) as exc:
            _raise_http_error(status.HTTP_400_BAD_REQUEST, exc)

    def get_run() -> RunSnapshot:
        return run_manager.snapshot()

    def start_run(payload: StartRunRequest) -> RunSnapshot:
        try:
            return run_manager.start(payload)
        except RunBusyError as exc:
            _raise_http_error(status.HTTP_409_CONFLICT, exc)

    def stop_run() -> RunSnapshot:
        try:
            return run_manager.stop()
        except RunNotActiveError as exc:
            _raise_http_error(status.HTTP_409_CONFLICT, exc)

    app.add_api_route("/", index, methods=["GET"], response_class=HTMLResponse)
    app.add_api_route(
        "/api/bootstrap",
        bootstrap,
        methods=["GET"],
        response_model=BootstrapResponse,
        dependencies=[session_dependency],
    )
    app.add_api_route(
        "/api/printers",
        save_printer,
        methods=["POST"],
        response_model=tuple[PrinterView, ...],
        dependencies=[session_dependency],
    )
    app.add_api_route(
        "/api/printers/delete",
        delete_printer,
        methods=["POST"],
        response_model=tuple[PrinterView, ...],
        dependencies=[session_dependency],
    )
    app.add_api_route(
        "/api/run",
        get_run,
        methods=["GET"],
        response_model=RunSnapshot,
        dependencies=[session_dependency],
    )
    app.add_api_route(
        "/api/run/start",
        start_run,
        methods=["POST"],
        response_model=RunSnapshot,
        dependencies=[session_dependency],
    )
    app.add_api_route(
        "/api/run/stop",
        stop_run,
        methods=["POST"],
        response_model=RunSnapshot,
        dependencies=[session_dependency],
    )
    return app


def _raise_http_error(status_code: int, error: Exception) -> NoReturn:
    raise HTTPException(status_code, str(error)) from error
