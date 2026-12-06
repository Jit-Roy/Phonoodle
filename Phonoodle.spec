# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller specification for Phonoodle Studio."""

import os

block_cipher = None
base_dir = os.path.abspath(SPECPATH)

datas = []
icons_dir = os.path.join(base_dir, "assets", "icons")
if os.path.isdir(icons_dir):
    datas.append((icons_dir, os.path.join("assets", "icons")))

binaries = []
dll_candidates = [
    os.path.join(base_dir, "assets", "bin", "phonoodle_engine.dll"),
    os.path.join(base_dir, "build", "bin", "Release", "phonoodle_engine.dll"),
    os.path.join(base_dir, "build", "engine", "bin", "Release", "phonoodle_engine.dll"),
]
for dll_path in dll_candidates:
    if os.path.isfile(dll_path):
        binaries.append((dll_path, "."))
        break

hiddenimports = [
    "PySide6.QtCore",
    "PySide6.QtGui",
    "PySide6.QtWidgets",
    "shiboken6",
    "soundfile",
    "phonoodle",
    "phonoodle.__main__",
    "phonoodle.engine_bridge",
    "phonoodle.models",
    "phonoodle.models.graph_model",
    "phonoodle.player_service",
    "phonoodle.ui",
    "phonoodle.ui.canvas",
    "phonoodle.ui.icons",
    "phonoodle.ui.main_window",
    "phonoodle.ui.panels",
    "phonoodle.ui.theme",
    "phonoodle.ui.widget_helpers",
    "phonoodle.ui.workflow_tabs",
]

icon_path = os.path.join(base_dir, "assets", "icons", "app_icon.ico")

a = Analysis(
    ["main.py"],
    pathex=[base_dir],
    binaries=binaries,
    datas=datas,
    hiddenimports=hiddenimports,
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        "PySide6.QtNetwork",
        "PySide6.QtQml",
        "PySide6.QtQuick",
        "PySide6.QtQuickWidgets",
        "PySide6.QtOpenGL",
        "PySide6.QtOpenGLWidgets",
        "PySide6.QtPdf",
        "PySide6.QtPdfWidgets",
        "PySide6.QtSvg",
        "PySide6.QtSvgWidgets",
        "PySide6.QtSql",
        "PySide6.QtMultimedia",
        "PySide6.QtMultimediaWidgets",
        "PySide6.QtPrintSupport",
        "PySide6.QtDBus",
        "PySide6.QtTest",
        "PySide6.QtConcurrent",
        "PySide6.QtXml",
        "torch",
        "torchvision",
        "torchaudio",
        "transformers",
        "scipy",
        "sklearn",
        "scikit-learn",
        "cv2",
        "onnxruntime",
        "triton",
        "playwright",
        "panel",
        "boto3",
        "botocore",
        "xarray",
        "statsmodels",
        "nltk",
        "spacy",
        "datasets",
        "tensorflow",
        "lightning",
        "hydra",
        "docutils",
        "yt_dlp",
        "PyQt5",
        "PyQt5.QtCore",
        "PyQt5.QtGui",
        "PyQt5.QtWidgets",
        "PyQt6",
        "PySide2",
        "tkinter",
        "unittest",
        "test",
        "IPython",
        "matplotlib",
        "sphinx",
        "notebook",
        "jupyter",
    ],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

# Strip unused Qt runtime DLLs, plugins, OpenSSL, and translations to reduce bundle size & launch scan latency
_EXCLUDED_BINARY_PREFIXES = (
    "opengl32sw",
    "qt6quick",
    "qt6qml",
    "qt6pdf",
    "qt6network",
    "qt6opengl",
    "qt6svg",
    "qt6virtualkeyboard",
    "qtnetwork.",
    "qtsvg.",
    "qtqml.",
    "qtquick.",
    "qtopengl.",
    "libcrypto-",
    "libssl-",
    "qdirect2d",
    "qtuiotouchplugin",
    "qcertonlybackend",
    "qopensslbackend",
    "qschannelbackend",
    "qjpeg",
    "qwebp",
    "qtiff",
    "qgif",
    "qsvg",
    "qicns",
    "qtga",
    "qwbmp",
)


def _keep_binary(entry) -> bool:
    dest_name = entry[0].replace("\\", "/").lower()
    base_name = os.path.basename(dest_name)
    if "/plugins/tls/" in dest_name:
        return False
    return not any(base_name.startswith(p) for p in _EXCLUDED_BINARY_PREFIXES)


def _keep_data(entry) -> bool:
    dest_name = entry[0].replace("\\", "/").lower()
    if dest_name.startswith("pyside6/translations/"):
        return False
    return True


a.binaries = [b for b in a.binaries if _keep_binary(b)]
a.datas = [d for d in a.datas if _keep_data(d)]

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="Phonoodle",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,
    disable_windowed_traceback=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=icon_path if os.path.isfile(icon_path) else None,
)

coll = COLLECT(
    exe,
    a.binaries,
    a.zipfiles,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name="Phonoodle",
)
