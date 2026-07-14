from __future__ import annotations

import socket
import webbrowser
from pathlib import Path
from threading import Timer
from typing import Annotated, Final

import typer
import uvicorn
from rich.console import Console

from slimenrf_bed_cal.app_config import DEFAULT_CONFIG_PATH
from slimenrf_bed_cal.gui_app import create_gui_app

LOOPBACK_HOST: Final = "127.0.0.1"
DEFAULT_GUI_PORT: Final = 8765


def main(
    config_file: Annotated[Path, typer.Option("--config", envvar="SLIME_BED_CAL_CONFIG")] = DEFAULT_CONFIG_PATH,
    port: Annotated[int, typer.Option("--port", min=1, max=65535)] = DEFAULT_GUI_PORT,
    open_browser: Annotated[bool, typer.Option("--browser/--no-browser")] = True,
) -> None:
    selected_port = _available_port(port)
    url = f"http://{LOOPBACK_HOST}:{selected_port}/"
    console = Console()
    if selected_port != port:
        console.print(f"[yellow]port {port} is busy; using {selected_port}[/yellow]")
    console.print(f"[green]SlimeNRF Bed Calibrator GUI[/green] {url}")
    console.print("[dim]Press Ctrl+C to stop the local GUI server.[/dim]")
    if open_browser:
        timer = Timer(0.8, _open_url, args=(url,))
        timer.daemon = True
        timer.start()
    config = uvicorn.Config(
        create_gui_app(config_file),
        host=LOOPBACK_HOST,
        port=selected_port,
        log_level="warning",
        access_log=False,
    )
    uvicorn.Server(config).run()


def _available_port(preferred: int) -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as candidate:
        candidate.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        try:
            candidate.bind((LOOPBACK_HOST, preferred))
        except OSError:
            candidate.bind((LOOPBACK_HOST, 0))
        return int(candidate.getsockname()[1])


def _open_url(url: str) -> None:
    _ = webbrowser.open(url, new=2)


def run() -> None:
    typer.run(main)


if __name__ == "__main__":
    run()
