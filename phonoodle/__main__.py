"""Module entrypoint for `python -m phonoodle`."""

from __future__ import annotations

import ctypes
import os
import sys
from pathlib import Path

from PySide6.QtGui import QIcon
from PySide6.QtWidgets import QApplication

from phonoodle import get_base_dir
from phonoodle.ui.main_window import PhonoodleMainWindow


def main() -> int:
    # Inform Windows Shell of explicit AppUserModelID so the taskbar binds Phonoodle's icon
    try:
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("PhonoodleStudio.Phonoodle.1.0")
    except Exception:
        pass

    app = QApplication(sys.argv)
    app.setApplicationName("Phonoodle")
    app.setOrganizationName("PhonoodleStudio")

    ico_path = os.path.join(get_base_dir(), "assets", "icons", "app_icon.ico")
    if os.path.exists(ico_path):
        app.setWindowIcon(QIcon(ico_path))

    win = PhonoodleMainWindow()
    if len(sys.argv) > 1:
        p = Path(sys.argv[1])
        if p.is_file():
            win.load_project_path(p)
    if win.isMaximized() or getattr(win, "_pending_maximized", False):
        win.showMaximized()
    else:
        win.show()
    win.raise_()
    win.activateWindow()
    return app.exec()


if __name__ == "__main__":
    raise SystemExit(main())
