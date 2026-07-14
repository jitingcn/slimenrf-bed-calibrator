import shutil
import subprocess
import sys
from pathlib import Path

from PyInstaller.config import CONF
from PyInstaller.utils.hooks import collect_data_files


PACKAGE_DATA = collect_data_files("slimenrf_bed_cal", includes=["static/*"])
COMMON_ANALYSIS = {
    "pathex": ["src"],
    "binaries": [],
    "hiddenimports": [],
    "hookspath": [],
    "hooksconfig": {},
    "runtime_hooks": [],
    "excludes": [],
    "noarchive": False,
    "optimize": 0,
}


def clear_bundled_python_executable_stack(analysis, label):
    if sys.platform != "linux":
        return
    patchelf = shutil.which("patchelf")
    if patchelf is None:
        raise SystemExit("patchelf is required to build portable Linux executables")
    for index, (destination, source, type_code) in enumerate(analysis.binaries):
        if Path(destination).name.startswith("libpython"):
            patched_library = Path(CONF["workpath"]) / f"{label}-{Path(source).name}"
            shutil.copy2(source, patched_library)
            subprocess.run([patchelf, "--clear-execstack", patched_library], check=True)
            analysis.binaries[index] = (destination, str(patched_library), type_code)
            return
    raise SystemExit("PyInstaller did not collect the Python shared library")


cli_analysis = Analysis(
    ["src/slimenrf_bed_cal/cli.py"],
    datas=[],
    **COMMON_ANALYSIS,
)
clear_bundled_python_executable_stack(cli_analysis, "cli")
cli_pyz = PYZ(cli_analysis.pure)
cli_executable = EXE(
    cli_pyz,
    cli_analysis.scripts,
    cli_analysis.binaries,
    cli_analysis.datas,
    [],
    name="slime-bed-cal",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    console=True,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)

gui_analysis = Analysis(
    ["src/slimenrf_bed_cal/gui.py"],
    datas=PACKAGE_DATA,
    **COMMON_ANALYSIS,
)
clear_bundled_python_executable_stack(gui_analysis, "gui")
gui_pyz = PYZ(gui_analysis.pure)
gui_executable = EXE(
    gui_pyz,
    gui_analysis.scripts,
    gui_analysis.binaries,
    gui_analysis.datas,
    [],
    name="slime-bed-cal-gui",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=True,
    console=True,
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
)
