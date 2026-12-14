"""Main Studio Window for Phonoodle — ComfyUI-faithful layout, workflow tabs & terminal."""

from __future__ import annotations

import json
import os
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional, Tuple

from PySide6.QtCore import QEvent, QSize, Qt, QTimer
from PySide6.QtGui import QAction, QIcon, QKeySequence
from shiboken6 import isValid
from PySide6.QtWidgets import (
    QApplication,
    QDockWidget,
    QFileDialog,
    QFrame,
    QHBoxLayout,
    QLabel,
    QLineEdit,
    QMainWindow,
    QMenuBar,
    QMessageBox,
    QPushButton,
    QScrollArea,
    QSizePolicy,
    QTabBar,
    QToolButton,
    QVBoxLayout,
    QWidget,
)

from phonoodle import get_base_dir
from phonoodle.engine_bridge import DeviceInfo, PhonoodleEngine, ProcessInfo
from phonoodle.models.graph_model import NodeType, ProjectModel
from phonoodle.ui.canvas import NodeCanvas
from phonoodle.ui.icons import ui_icon, workflow_tab_icon
from phonoodle.ui.panels import BottomTelemetryPanel, LeftPalettePanel
from phonoodle.ui.widget_helpers import resolve_project_process_bindings
from phonoodle.ui.workflow_tabs import WorkflowTabBar
from phonoodle.ui.theme import (
    COMFY_STROKE,
    COMFY_TEXT_MUTED,
    COMFY_TEXT_SECONDARY,
    ONENOTE_SECTION_COLORS,
    STUDIO_STYLESHEET,
)

if sys.platform == "win32":
    import ctypes
    from ctypes import wintypes

    _user32 = ctypes.windll.user32
    _WM_SETICON = 0x0080
    _WM_NCHITTEST = 0x0084
    _WM_MOUSEMOVE = 0x0200
    _WM_LBUTTONDOWN = 0x0201
    _WM_MOUSELEAVE = 0x02A3
    _HTCLIENT = 1
    _HTCAPTION = 2
    _HTLEFT = 10
    _HTRIGHT = 11
    _HTTOP = 12
    _HTTOPLEFT = 13
    _HTTOPRIGHT = 14
    _HTBOTTOM = 15
    _HTBOTTOMLEFT = 16
    _HTBOTTOMRIGHT = 17
    _ICON_SMALL = 0
    _ICON_BIG = 1
    _IMAGE_ICON = 1
    _LR_LOADFROMFILE = 0x00000010


def get_default_cache_dir() -> Path:
    """Return Windows Local AppData directory (%LOCALAPPDATA%\\Phonoodle)."""
    base = (
        os.environ.get("LOCALAPPDATA")
        or os.environ.get("APPDATA")
        or str(Path.home())
    )
    target_dir = Path(base) / "Phonoodle"
    target_dir.mkdir(parents=True, exist_ok=True)
    return target_dir


def get_default_cache_path() -> Path:
    return get_default_cache_dir() / "workspace_cache.json"


DEFAULT_CACHE_PATH = get_default_cache_path()


@dataclass
class WorkflowTabState:
    """In-memory state backing one open ComfyUI workflow tab."""

    tab_id: int
    title: str
    project: ProjectModel
    file_path: Optional[Path] = None
    dirty: bool = False
    view_state: Optional[Dict[str, float]] = None
    engine: Any = None
    owns_engine: bool = True
    _icon_running_state: Optional[bool] = None

    def base_title(self) -> str:
        return self.file_path.stem if self.file_path is not None else self.title

    def display_title(self) -> str:
        name = self.base_title()
        return f"{name} *" if self.dirty else name


class _TabRenameLineEdit(QLineEdit):
    """Inline workflow tab title editor supporting Enter commit, focus-out commit, and Escape cancel."""

    def __init__(self, text: str, parent=None) -> None:
        super().__init__(text, parent)
        self.cancelled = False
        self.commit_fn = None

    def keyPressEvent(self, event) -> None:  # noqa: N802
        if event.key() == Qt.Key.Key_Escape:
            self.cancelled = True
            self.hide()
            if self.commit_fn is not None:
                self.commit_fn()
            else:
                self.clearFocus()
                self.deleteLater()
            event.accept()
            return
        super().keyPressEvent(event)

    def focusOutEvent(self, event) -> None:  # noqa: N802
        super().focusOutEvent(event)
        if self.commit_fn is not None:
            self.commit_fn()


class _WorkflowTabScrollArea(QScrollArea):
    """Shrink-capable horizontal viewport for workflow tabs so caption buttons stay pinned."""

    def __init__(self, tab_bar: WorkflowTabBar, parent: Optional[QWidget] = None) -> None:
        super().__init__(parent)
        self._tab_bar = tab_bar
        self.setFrameShape(QFrame.Shape.NoFrame)
        self.setHorizontalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.setVerticalScrollBarPolicy(Qt.ScrollBarPolicy.ScrollBarAlwaysOff)
        self.setWidgetResizable(False)
        self.setFixedHeight(38)
        self.setSizePolicy(QSizePolicy.Policy.Maximum, QSizePolicy.Policy.Fixed)
        self.setStyleSheet("QScrollArea { background: transparent; border: none; }")
        self.viewport().setStyleSheet("background: transparent;")
        self.setWidget(tab_bar)

    def sizeHint(self) -> QSize:
        return QSize(max(1, self._tab_bar.width()), 38)

    def minimumSizeHint(self) -> QSize:
        return QSize(48, 38)

    def wheelEvent(self, event) -> None:  # noqa: N802
        delta = event.angleDelta().x() or event.angleDelta().y()
        if delta != 0:
            sb = self.horizontalScrollBar()
            sb.setValue(sb.value() - delta // 2)
            event.accept()
            return
        super().wheelEvent(event)


class PhonoodleMainWindow(QMainWindow):
    """Studio main window with ComfyUI workflow tabs, inline node canvas, and closable terminal."""

    def __init__(
        self,
        engine: Optional[PhonoodleEngine] = None,
        auto_start: bool = True,
        cache_path: Optional[Path] = None,
        restore_cache: bool = True,
        engine_factory: Optional[Callable[[], Any]] = None,
    ) -> None:
        super().__init__()
        self.setWindowFlags(
            Qt.WindowType.Window
            | Qt.WindowType.FramelessWindowHint
            | Qt.WindowType.WindowSystemMenuHint
            | Qt.WindowType.WindowMinMaxButtonsHint
        )
        self.setWindowTitle("Untitled Workflow — Phonoodle Studio")
        app = QApplication.instance()
        app_icon = app.windowIcon() if isinstance(app, QApplication) else QIcon()
        if not app_icon.isNull():
            self.setWindowIcon(app_icon)
        else:
            ico_path = os.path.join(get_base_dir(), "assets", "icons", "app_icon.ico")
            if os.path.exists(ico_path):
                self.setWindowIcon(QIcon(ico_path))
            else:
                self.setWindowIcon(ui_icon("app_brand", 32))
        self.setMinimumSize(780, 500)
        self.resize(1380, 820)
        screen = QApplication.primaryScreen()
        if screen is not None:
            avail = screen.availableGeometry()
            if self.width() > avail.width() - 40 or self.height() > avail.height() - 40:
                self.resize(min(self.width(), avail.width() - 40), min(self.height(), avail.height() - 40))

        self.setStyleSheet(STUDIO_STYLESHEET)

        self._engine_factory = engine_factory
        initial_engine = engine if engine is not None else self._create_tab_engine()
        self.engine = initial_engine
        self._owns_engine = engine is None
        self.cache_path = (
            cache_path
            if cache_path is not None
            else get_default_cache_path()
        )
        self._persist_cache = bool(restore_cache or cache_path is not None)
        self._cache_dirty = False
        self._restoring_cache = False
        self._switching_tabs = False
        self._closing = False
        self._ui_ready = False
        self._shown_once = False
        self._win32_icon_applied = False
        self._hovered_caption_btn: Optional[QToolButton] = None
        self._pending_maximized = False
        self._processes_loaded = False
        self._cached_palette_width = 260
        self._cached_terminal_height = 210
        self._palette_visible = True
        self._terminal_visible = True
        self._pending_ui_restore: Optional[Dict[str, Any]] = None
        self._baseline_ui_state: Optional[Dict[str, Any]] = None
        self._next_tab_seq = 1

        self.project = ProjectModel()
        self.project_path: Optional[Path] = None
        self._tabs: List[WorkflowTabState] = [
            WorkflowTabState(
                tab_id=self._next_tab_seq,
                title="Untitled Workflow",
                project=self.project,
                engine=initial_engine,
                owns_engine=(engine is None),
            )
        ]
        self._active_tab_id: int = self._tabs[0].tab_id
        self._tab_rename_editor: Optional[_TabRenameLineEdit] = None

        self._devices: List[DeviceInfo] = []
        self._processes: List[ProcessInfo] = []
        self._last_device_seq = -1
        self._last_proc_poll_ts = 0.0
        self._transient_status_until: float = 0.0

        self._cache_timer = QTimer(self)
        self._cache_timer.setSingleShot(True)
        self._cache_timer.setInterval(450)
        self._cache_timer.timeout.connect(self.save_workspace_cache)

        # Central infinite node patchbay canvas
        self.canvas = NodeCanvas(self.project, self)
        self.setCentralWidget(self.canvas)

        # Left Palette + Closable Bottom Terminal (Right sidebar removed: arguments live inline on nodes!)
        self.left_panel = LeftPalettePanel(self)
        self.bottom_panel = BottomTelemetryPanel(self)

        self._build_docks()
        self._build_topbar_and_menus()
        self._build_status_strip()
        self._connect_signals()

        self._refresh_devices_catalog()
        if restore_cache:
            self.load_workspace_cache()
        self._sync_window_title()

        if self._has_named_app_capture() and not self._processes_loaded:
            self._ensure_processes_populated()
        else:
            QTimer.singleShot(0, self._ensure_processes_populated)

        if auto_start:
            self.start_engine()

        self._poll_timer = QTimer(self)
        self._poll_timer.setInterval(120)
        self._poll_timer.timeout.connect(self._poll_engine_telemetry)
        self._poll_timer.start()

    # ----- Layout Construction -----

    def _build_docks(self) -> None:
        self.left_dock = QDockWidget("Palette && Sources", self)
        empty_left_title = QWidget(self.left_dock)
        empty_left_title.setFixedHeight(0)
        self.left_dock.setTitleBarWidget(empty_left_title)
        self.left_dock.setWidget(self.left_panel)
        self.left_dock.setMinimumWidth(200)
        self.left_dock.setMaximumWidth(560)
        self.addDockWidget(Qt.DockWidgetArea.LeftDockWidgetArea, self.left_dock)

        self.bottom_dock = QDockWidget("Meters, Status & Logs", self)
        # ComfyUI terminal style: tab header + right-corner 'x' button without redundant OS title strip
        empty_title = QWidget(self.bottom_dock)
        empty_title.setFixedHeight(0)
        self.bottom_dock.setTitleBarWidget(empty_title)
        self.bottom_dock.setWidget(self.bottom_panel)
        self.bottom_dock.setMinimumHeight(120)
        self.bottom_dock.setMaximumHeight(560)
        self.addDockWidget(Qt.DockWidgetArea.BottomDockWidgetArea, self.bottom_dock)

        self.resizeDocks([self.left_dock], [self._cached_palette_width], Qt.Orientation.Horizontal)
        self.resizeDocks([self.bottom_dock], [self._cached_terminal_height], Qt.Orientation.Vertical)
        self.left_dock.installEventFilter(self)
        self.bottom_dock.installEventFilter(self)
        app = QApplication.instance()
        if isinstance(app, QApplication):
            app.installEventFilter(self)

    def _build_topbar_and_menus(self) -> None:
        self.top_bar = QWidget(self)
        self.top_bar.setObjectName("ComfyTopBar")
        self.top_bar.setFixedHeight(38)
        top_lay = QHBoxLayout(self.top_bar)
        top_lay.setContentsMargins(8, 0, 0, 0)
        top_lay.setSpacing(4)

        self._title_brand_lbl = QLabel(self.top_bar)
        self._title_brand_lbl.setFixedSize(22, 22)
        self._title_brand_lbl.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self._title_brand_lbl.setPixmap(ui_icon("app_brand", 18).pixmap(18, 18))
        self._title_brand_lbl.setToolTip("Phonoodle Studio")
        top_lay.addWidget(self._title_brand_lbl, 0, Qt.AlignmentFlag.AlignVCenter)

        # Actions (bound with global shortcuts so Ctrl+A / Ctrl+S / Ctrl+Z / Ctrl+Y / Ctrl+` always work)
        self.act_new = QAction(ui_icon("new_workflow", 16), "New Workflow", self)
        self.act_new.setShortcut(QKeySequence.StandardKey.New)
        self.act_new.triggered.connect(self.new_project_tab)

        self.act_open = QAction(ui_icon("open_file", 16), "Open Workflow...", self)
        self.act_open.setShortcut(QKeySequence.StandardKey.Open)
        self.act_open.triggered.connect(self.open_project_dialog)

        self.act_save = QAction(ui_icon("save_file", 16), "Save Workflow", self)
        self.act_save.setShortcut(QKeySequence.StandardKey.Save)
        self.act_save.triggered.connect(self.save_project)

        self.act_save_as = QAction(ui_icon("save_as", 16), "Save Workflow As...", self)
        self.act_save_as.setShortcut(QKeySequence("Ctrl+Shift+S"))
        self.act_save_as.triggered.connect(self.save_project_as_dialog)

        self.act_close_tab = QAction("Close Workflow Tab", self)
        self.act_close_tab.setShortcut(QKeySequence("Ctrl+W"))
        self.act_close_tab.triggered.connect(
            lambda: self.close_workflow_tab(self.workflow_tabs.currentIndex())
        )

        self.act_undo = self.canvas.undo_stack.createUndoAction(self, "Undo")
        self.act_undo.setIcon(ui_icon("undo", 16))
        self.act_undo.setShortcut(QKeySequence.StandardKey.Undo)

        self.act_redo = self.canvas.undo_stack.createRedoAction(self, "Redo")
        self.act_redo.setIcon(ui_icon("redo", 16))
        self.act_redo.setShortcuts([QKeySequence.StandardKey.Redo, QKeySequence("Ctrl+Shift+Z")])

        self.act_select_all = QAction(ui_icon("select_all", 16), "Select All Nodes", self)
        self.act_select_all.setShortcut(QKeySequence.StandardKey.SelectAll)
        self.act_select_all.triggered.connect(self.select_all_action)

        self.act_group = QAction(ui_icon("group", 16), "Group Selected Nodes", self)
        self.act_group.setShortcut(QKeySequence("Ctrl+G"))
        self.act_group.triggered.connect(lambda: self.canvas.group_selected_action())

        self.act_delete = QAction(ui_icon("delete", 16), "Delete Selected", self)
        self.act_delete.triggered.connect(self.canvas.delete_selected_action)

        self.act_toggle_terminal = QAction(ui_icon("terminal", 16), "Meters, Status & Logs Terminal", self)
        self.act_toggle_terminal.setCheckable(True)
        self.act_toggle_terminal.setChecked(True)
        self.act_toggle_terminal.setShortcut(QKeySequence("Ctrl+`"))
        self.act_toggle_terminal.triggered.connect(self.set_terminal_visible)

        self.act_toggle_palette = QAction(ui_icon("palette", 16), "Node Palette Sidebar", self)
        self.act_toggle_palette.setCheckable(True)
        self.act_toggle_palette.setChecked(True)
        self.act_toggle_palette.triggered.connect(self.set_palette_visible)

        self.act_zoom_in = QAction(ui_icon("zoom_in", 16), "Zoom In", self)
        self.act_zoom_in.setShortcut(QKeySequence("Ctrl+="))
        self.act_zoom_in.triggered.connect(self.canvas.zoom_in)

        self.act_zoom_out = QAction(ui_icon("zoom_out", 16), "Zoom Out", self)
        self.act_zoom_out.setShortcut(QKeySequence("Ctrl+-"))
        self.act_zoom_out.triggered.connect(self.canvas.zoom_out)

        self.act_zoom_reset = QAction(ui_icon("zoom_fit", 16), "Reset View", self)
        self.act_zoom_reset.setShortcut(QKeySequence("Ctrl+0"))
        self.act_zoom_reset.triggered.connect(self.canvas.fit_view)

        self.act_engine_toggle = QAction(ui_icon("play", 16), "Start Audio Engine", self)
        self.act_engine_toggle.setCheckable(True)
        self.act_engine_toggle.triggered.connect(self._toggle_engine)

        self.act_refresh = QAction(ui_icon("refresh", 16), "Refresh Devices & Processes", self)
        self.act_refresh.setShortcut(QKeySequence("F5"))
        self.act_refresh.triggered.connect(lambda: self.refresh_devices_and_processes(log_feedback=True))

        # Compact inline Menu Bar on left of single-row top bar
        self.menu_bar = QMenuBar(self.top_bar)
        self.menu_bar.setNativeMenuBar(False)
        file_m = self.menu_bar.addMenu("File")
        file_m.addAction(self.act_new)
        file_m.addAction(self.act_open)
        file_m.addAction(self.act_save)
        file_m.addAction(self.act_save_as)
        file_m.addAction(self.act_close_tab)
        file_m.addSeparator()
        file_m.addAction("Exit", self.close)

        edit_m = self.menu_bar.addMenu("Edit")
        edit_m.addAction(self.act_undo)
        edit_m.addAction(self.act_redo)
        edit_m.addSeparator()
        edit_m.addAction(self.act_select_all)
        edit_m.addAction(self.act_group)
        edit_m.addAction(self.act_delete)

        view_m = self.menu_bar.addMenu("View")
        view_m.addAction(self.act_toggle_terminal)
        view_m.addAction(self.act_toggle_palette)
        view_m.addSeparator()
        view_m.addAction(self.act_zoom_in)
        view_m.addAction(self.act_zoom_out)
        view_m.addAction(self.act_zoom_reset)

        eng_m = self.menu_bar.addMenu("Engine")
        eng_m.addAction(self.act_engine_toggle)
        eng_m.addAction(self.act_refresh)

        self.menu_bar.adjustSize()
        self.menu_bar.setFixedHeight(self.menu_bar.sizeHint().height())
        top_lay.addWidget(self.menu_bar, 0, Qt.AlignmentFlag.AlignVCenter)

        self._title_left_sep = QFrame(self.top_bar)
        self._title_left_sep.setFrameShape(QFrame.Shape.VLine)
        self._title_left_sep.setFixedWidth(1)
        self._title_left_sep.setFixedHeight(20)
        self._title_left_sep.setStyleSheet(f"background-color: {COMFY_STROKE};")
        top_lay.addWidget(self._title_left_sep, 0, Qt.AlignmentFlag.AlignVCenter)

        # Workflow Tabs + '+' New Blank Workflow Button
        self.workflow_tabs = WorkflowTabBar(self.top_bar)
        self.workflow_tabs.setObjectName("WorkflowTabs")
        self.workflow_tabs.setIconSize(QSize(10, 10))
        self._add_workflow_tab_item(self._tabs[0])
        self.workflow_tabs.currentChanged.connect(self._on_workflow_tab_changed)
        self.workflow_tabs.tabMoved.connect(self._on_workflow_tab_moved)
        self.workflow_tabs.tabBarDoubleClicked.connect(self._begin_tab_rename)
        self._workflow_tab_scroll = _WorkflowTabScrollArea(self.workflow_tabs, self.top_bar)
        self.workflow_tabs.installEventFilter(self)
        top_lay.addWidget(self._workflow_tab_scroll, 0, Qt.AlignmentFlag.AlignVCenter)

        self.btn_new_tab = QToolButton(self.top_bar)
        self.btn_new_tab.setObjectName("NewWorkflowButton")
        self.btn_new_tab.setText("+")
        self.btn_new_tab.setFixedSize(26, 26)
        self.btn_new_tab.setToolTip("New Blank Workflow (Ctrl+N)")
        self.btn_new_tab.setAccessibleName("New Blank Workflow")
        self.btn_new_tab.clicked.connect(self.new_project_tab)
        top_lay.addWidget(self.btn_new_tab, 0, Qt.AlignmentFlag.AlignVCenter)

        top_lay.addStretch(1)

        # Right Action Cluster (Undo / Redo / Save / Refresh + Run/Stop)
        self.btn_undo = QToolButton(self.top_bar)
        self.btn_undo.setObjectName("ComfyFlatIconBtn")
        self.btn_undo.setIcon(ui_icon("undo", 16))
        self.btn_undo.setIconSize(QSize(16, 16))
        self.btn_undo.setToolTip("Undo (Ctrl+Z)")
        self.btn_undo.setEnabled(False)
        self.btn_undo.clicked.connect(self.canvas.undo_stack.undo)
        top_lay.addWidget(self.btn_undo, 0, Qt.AlignmentFlag.AlignVCenter)

        self.btn_redo = QToolButton(self.top_bar)
        self.btn_redo.setObjectName("ComfyFlatIconBtn")
        self.btn_redo.setIcon(ui_icon("redo", 16))
        self.btn_redo.setIconSize(QSize(16, 16))
        self.btn_redo.setToolTip("Redo (Ctrl+Y)")
        self.btn_redo.setEnabled(False)
        self.btn_redo.clicked.connect(self.canvas.undo_stack.redo)
        top_lay.addWidget(self.btn_redo, 0, Qt.AlignmentFlag.AlignVCenter)

        self.btn_save = QToolButton(self.top_bar)
        self.btn_save.setObjectName("ComfyIconBtn")
        self.btn_save.setIcon(ui_icon("save_file", 14))
        self.btn_save.setIconSize(QSize(14, 14))
        self.btn_save.setToolButtonStyle(Qt.ToolButtonStyle.ToolButtonTextBesideIcon)
        self.btn_save.setText("Save")
        self.btn_save.setToolTip("Save Workflow (Ctrl+S)")
        self.btn_save.clicked.connect(self.save_project)
        top_lay.addWidget(self.btn_save, 0, Qt.AlignmentFlag.AlignVCenter)

        self.btn_refresh = QToolButton(self.top_bar)
        self.btn_refresh.setObjectName("ComfyIconBtn")
        self.btn_refresh.setIcon(ui_icon("refresh", 14))
        self.btn_refresh.setIconSize(QSize(14, 14))
        self.btn_refresh.setToolButtonStyle(Qt.ToolButtonStyle.ToolButtonTextBesideIcon)
        self.btn_refresh.setText("Refresh")
        self.btn_refresh.setToolTip("Refresh Windows Audio Devices & Processes (F5)")
        self.btn_refresh.clicked.connect(lambda: self.refresh_devices_and_processes(log_feedback=True))
        top_lay.addWidget(self.btn_refresh, 0, Qt.AlignmentFlag.AlignVCenter)

        self.btn_engine = QPushButton(" Run", self.top_bar)
        self.btn_engine.setObjectName("ComfyRunButton")
        self.btn_engine.setIcon(ui_icon("play_btn", 12))
        self.btn_engine.setIconSize(QSize(12, 12))
        self.btn_engine.setProperty("running", False)
        self.btn_engine.setToolTip("Start / Stop Real-Time Audio Engine")
        self.btn_engine.clicked.connect(self._on_run_button_clicked)
        top_lay.addWidget(self.btn_engine, 0, Qt.AlignmentFlag.AlignVCenter)

        top_lay.addSpacing(4)

        win_ctrl_box = QWidget(self.top_bar)
        win_ctrl_box.setFixedSize(138, 38)
        win_ctrl_lay = QHBoxLayout(win_ctrl_box)
        win_ctrl_lay.setContentsMargins(0, 0, 0, 0)
        win_ctrl_lay.setSpacing(0)

        self.btn_win_min = QToolButton(win_ctrl_box)
        self.btn_win_min.setObjectName("WindowCaptionBtn")
        self.btn_win_min.setFixedSize(46, 38)
        self.btn_win_min.setIcon(ui_icon("win_minimize", 11))
        self.btn_win_min.setIconSize(QSize(11, 11))
        self.btn_win_min.setToolTip("Minimize")
        self.btn_win_min.clicked.connect(self.showMinimized)
        win_ctrl_lay.addWidget(self.btn_win_min)

        self.btn_win_max = QToolButton(win_ctrl_box)
        self.btn_win_max.setObjectName("WindowCaptionBtn")
        self.btn_win_max.setFixedSize(46, 38)
        self.btn_win_max.setIcon(ui_icon("win_maximize", 11))
        self.btn_win_max.setIconSize(QSize(11, 11))
        self.btn_win_max.setToolTip("Maximize")
        self.btn_win_max.clicked.connect(self._toggle_window_maximized)
        win_ctrl_lay.addWidget(self.btn_win_max)

        self.btn_win_close = QToolButton(win_ctrl_box)
        self.btn_win_close.setObjectName("WindowCloseBtn")
        self.btn_win_close.setFixedSize(46, 38)
        self.btn_win_close.setIcon(ui_icon("win_close", 11))
        self.btn_win_close.setIconSize(QSize(11, 11))
        self.btn_win_close.setToolTip("Close")
        self.btn_win_close.clicked.connect(self.close)
        self.btn_win_close.installEventFilter(self)
        win_ctrl_lay.addWidget(self.btn_win_close)

        top_lay.addWidget(win_ctrl_box, 0, Qt.AlignmentFlag.AlignVCenter)

        self._title_drag_widgets = (
            self.top_bar,
            self._title_brand_lbl,
            self._title_left_sep,
        )

        self.setMenuWidget(self.top_bar)

        # Register actions directly on window so shortcuts fire regardless of focus
        for act in (
            self.act_new,
            self.act_open,
            self.act_save,
            self.act_save_as,
            self.act_close_tab,
            self.act_undo,
            self.act_redo,
            self.act_select_all,
            self.act_group,
            self.act_toggle_terminal,
            self.act_zoom_in,
            self.act_zoom_out,
            self.act_zoom_reset,
            self.act_refresh,
        ):
            self.addAction(act)

    def _build_status_strip(self) -> None:
        strip = QWidget(self)
        strip.setObjectName("BottomToggleStrip")
        strip.setFixedHeight(26)
        lay = QHBoxLayout(strip)
        lay.setContentsMargins(12, 2, 10, 2)
        lay.setSpacing(10)

        self.lbl_status_engine = QLabel("Engine Stopped", strip)
        self.lbl_status_engine.setStyleSheet(f"color: {COMFY_TEXT_MUTED}; font-size: 11px;")
        lay.addWidget(self.lbl_status_engine)
        lay.addStretch(1)

        self.btn_status_palette = QToolButton(strip)
        self.btn_status_palette.setObjectName("TerminalToggleBtn")
        self.btn_status_palette.setIcon(ui_icon("palette", 13))
        self.btn_status_palette.setIconSize(QSize(13, 13))
        self.btn_status_palette.setToolButtonStyle(Qt.ToolButtonStyle.ToolButtonTextBesideIcon)
        self.btn_status_palette.setText("Node Palette")
        self.btn_status_palette.setCheckable(True)
        self.btn_status_palette.setChecked(True)
        self.btn_status_palette.setToolTip("Open / Close Node Palette Sidebar")
        self.btn_status_palette.clicked.connect(self.toggle_palette_panel)
        lay.addWidget(self.btn_status_palette)

        self.btn_status_terminal = QToolButton(strip)
        self.btn_status_terminal.setObjectName("TerminalToggleBtn")
        self.btn_status_terminal.setIcon(ui_icon("terminal", 13))
        self.btn_status_terminal.setIconSize(QSize(13, 13))
        self.btn_status_terminal.setToolButtonStyle(Qt.ToolButtonStyle.ToolButtonTextBesideIcon)
        self.btn_status_terminal.setText("Terminal")
        self.btn_status_terminal.setCheckable(True)
        self.btn_status_terminal.setChecked(True)
        self.btn_status_terminal.setToolTip("Open / Close Meters, Status & Logs Terminal (Ctrl+`)")
        self.btn_status_terminal.clicked.connect(self.toggle_terminal_panel)
        lay.addWidget(self.btn_status_terminal)

        sb = self.statusBar()
        sb.setSizeGripEnabled(False)
        sb.setContentsMargins(0, 0, 0, 0)
        sb.addPermanentWidget(strip, 1)

    def _connect_signals(self) -> None:
        self.left_panel.add_node_requested.connect(self._on_add_node_from_palette)
        self.left_panel.close_requested.connect(lambda: self.set_palette_visible(False))

        self.bottom_panel.close_requested.connect(lambda: self.set_terminal_visible(False))
        self.bottom_dock.visibilityChanged.connect(self._on_terminal_dock_visibility)
        self.left_dock.visibilityChanged.connect(self._on_palette_dock_visibility)
        self.left_panel.tabs.currentChanged.connect(lambda _idx: self._on_ui_state_changed())
        self.bottom_panel.tabs.currentChanged.connect(lambda _idx: self._on_ui_state_changed())

        self.canvas.graph_changed.connect(self.sync_graph_to_engine)
        self.canvas.workspace_modified.connect(self._on_canvas_workspace_modified)
        self.canvas.viewport_changed.connect(self.schedule_cache_save)
        self.canvas.validation_error.connect(self._on_validation_error)
        self.canvas.float_param_changed.connect(self._on_float_param_changed)
        self.canvas.int_param_changed.connect(self._on_int_param_changed)

        self.canvas.undo_stack.canUndoChanged.connect(lambda _=None: self._update_undo_redo_buttons())
        self.canvas.undo_stack.canRedoChanged.connect(lambda _=None: self._update_undo_redo_buttons())
        self.canvas.undo_stack.undoTextChanged.connect(lambda _=None: self._update_undo_redo_buttons())
        self.canvas.undo_stack.redoTextChanged.connect(lambda _=None: self._update_undo_redo_buttons())

    # ----- Bottom Terminal & Palette Open/Close -----

    def _is_window_minimized(self) -> bool:
        return bool(self.isMinimized()) or bool(self.windowState() & Qt.WindowState.WindowMinimized)

    def _should_ignore_dock_visibility(self, dock: QDockWidget, visible: bool) -> bool:
        if self._closing or self._restoring_cache or not self.isVisible() or self._is_window_minimized():
            return True
        if not visible and not dock.isHidden():
            return True
        return False

    def _on_ui_state_changed(self) -> None:
        if self._ui_ready and not self._closing and not self._restoring_cache:
            self.schedule_cache_save()

    def _on_palette_dock_visibility(self, visible: bool) -> None:
        if self._should_ignore_dock_visibility(self.left_dock, visible):
            return
        self._sync_palette_toggle_state(visible)
        self._palette_visible = bool(visible)
        self._on_ui_state_changed()

    def _on_terminal_dock_visibility(self, visible: bool) -> None:
        if self._should_ignore_dock_visibility(self.bottom_dock, visible):
            return
        self._sync_terminal_toggle_state(visible)
        self._terminal_visible = bool(visible)
        self._on_ui_state_changed()

    def _flush_ui_cache_save(self) -> None:
        if self._ui_ready and not self._closing and not self._restoring_cache and self._persist_cache:
            self._cache_timer.stop()
            self.save_workspace_cache()

    def set_palette_visible(self, visible: bool) -> None:
        if not self._closing and not self._restoring_cache:
            self._palette_visible = bool(visible)
        self.left_dock.setVisible(visible)
        if visible:
            self.left_dock.raise_()
            self.resizeDocks([self.left_dock], [self._cached_palette_width], Qt.Orientation.Horizontal)
        self._sync_palette_toggle_state(visible)
        self._flush_ui_cache_save()

    def toggle_palette_panel(self) -> None:
        self.set_palette_visible(not self._palette_visible)

    def _sync_palette_toggle_state(self, visible: bool) -> None:
        for ctrl in (self.btn_status_palette, self.act_toggle_palette):
            ctrl.blockSignals(True)
            ctrl.setChecked(visible)
            ctrl.blockSignals(False)

    def set_terminal_visible(self, visible: bool) -> None:
        if not self._closing and not self._restoring_cache:
            self._terminal_visible = bool(visible)
        self.bottom_dock.setVisible(visible)
        if visible:
            self.bottom_dock.raise_()
            self.resizeDocks([self.bottom_dock], [self._cached_terminal_height], Qt.Orientation.Vertical)
        self._sync_terminal_toggle_state(visible)
        self._flush_ui_cache_save()

    def toggle_terminal_panel(self) -> None:
        self.set_terminal_visible(not self._terminal_visible)

    def _sync_terminal_toggle_state(self, visible: bool) -> None:
        for ctrl in (self.btn_status_terminal, self.act_toggle_terminal):
            ctrl.blockSignals(True)
            ctrl.setChecked(visible)
            ctrl.blockSignals(False)

    def _collect_ui_state(self) -> Dict[str, Any]:
        is_min = self._is_window_minimized()
        is_max = bool(self.isMaximized()) or bool(self.windowState() & Qt.WindowState.WindowMaximized)
        ng = self.normalGeometry()
        geom = (
            ng
            if ((is_max or is_min) and ng.isValid() and ng.width() >= 200 and ng.height() >= 200)
            else self.geometry()
        )
        if not self._closing and not is_min and self.isVisible():
            if self._palette_visible and self.left_dock.isVisible() and self.left_dock.width() > 0:
                self._cached_palette_width = max(200, int(self.left_dock.width()))
            if self._terminal_visible and self.bottom_dock.isVisible() and self.bottom_dock.height() > 0:
                self._cached_terminal_height = max(120, int(self.bottom_dock.height()))
        return {
            "window_x": int(geom.x()),
            "window_y": int(geom.y()),
            "window_width": int(geom.width()),
            "window_height": int(geom.height()),
            "window_maximized": is_max,
            "palette_visible": bool(self._palette_visible),
            "palette_width": int(self._cached_palette_width),
            "palette_tab": int(self.left_panel.tabs.currentIndex()),
            "terminal_visible": bool(self._terminal_visible),
            "terminal_height": int(self._cached_terminal_height),
            "terminal_tab": int(self.bottom_panel.tabs.currentIndex()),
        }

    def _apply_pending_ui_restore(self, include_maximized: bool = False) -> None:
        ui = self._pending_ui_restore
        if not isinstance(ui, dict):
            return
        self._restoring_cache = True
        try:
            self.left_dock.setVisible(bool(ui["palette_visible"]))
            self._sync_palette_toggle_state(bool(ui["palette_visible"]))
            self.bottom_dock.setVisible(bool(ui["terminal_visible"]))
            self._sync_terminal_toggle_state(bool(ui["terminal_visible"]))
            self.resizeDocks([self.left_dock], [int(ui["palette_width"])], Qt.Orientation.Horizontal)
            self.resizeDocks([self.bottom_dock], [int(ui["terminal_height"])], Qt.Orientation.Vertical)
            if include_maximized and ui.get("window_maximized"):
                self.setWindowState(self.windowState() | Qt.WindowState.WindowMaximized)
        finally:
            self._restoring_cache = False

    def _finalize_initial_ui(self) -> None:
        if self._closing:
            return
        if self._pending_ui_restore is not None:
            self._apply_pending_ui_restore(include_maximized=True)
            self._pending_ui_restore = None
        self._sync_win32_corner_preference()
        self._sync_window_max_button()
        self._baseline_ui_state = self._collect_ui_state()
        self._ui_ready = True

    def _restore_ui_state(self, ui: Dict[str, Any]) -> None:
        if not isinstance(ui, dict):
            return
        screen = QApplication.primaryScreen()
        avail = screen.availableGeometry() if screen is not None else None
        try:
            w = max(780, int(ui.get("window_width", self.width())))
            h = max(500, int(ui.get("window_height", self.height())))
            x = int(ui.get("window_x", self.x()))
            y = int(ui.get("window_y", self.y()))
            if avail is not None:
                w = min(w, avail.width())
                h = min(h, avail.height())
                x = max(avail.left(), min(x, avail.right() - min(w, 240)))
                y = max(avail.top(), min(y, avail.bottom() - min(h, 180)))
            self.setGeometry(x, y, w, h)
        except (TypeError, ValueError):
            pass

        pal_vis = bool(ui.get("palette_visible", True))
        term_vis = bool(ui.get("terminal_visible", True))
        pal_w = max(200, min(560, int(ui.get("palette_width", self._cached_palette_width))))
        term_h = max(120, min(560, int(ui.get("terminal_height", self._cached_terminal_height))))
        pal_tab = int(ui.get("palette_tab", 0))
        term_tab = int(ui.get("terminal_tab", 0))
        is_max = bool(ui.get("window_maximized", False))

        self._palette_visible = pal_vis
        self._terminal_visible = term_vis
        self._cached_palette_width = pal_w
        self._cached_terminal_height = term_h

        if 0 <= pal_tab < self.left_panel.tabs.count():
            self.left_panel.tabs.setCurrentIndex(pal_tab)
        if 0 <= term_tab < self.bottom_panel.tabs.count():
            self.bottom_panel.tabs.setCurrentIndex(term_tab)

        self._pending_maximized = is_max
        self._pending_ui_restore = {
            "window_maximized": is_max,
            "palette_visible": pal_vis,
            "palette_width": pal_w,
            "terminal_visible": term_vis,
            "terminal_height": term_h,
        }
        self._apply_pending_ui_restore(include_maximized=False)

    # ----- Workflow Tabs & Dirty (*) State -----

    def _active_tab(self) -> WorkflowTabState:
        idx = self.workflow_tabs.currentIndex()
        if 0 <= idx < len(self._tabs):
            return self._tabs[idx]
        return self._tabs[0]

    def _tab_accent_color(self, tab: WorkflowTabState) -> str:
        return ONENOTE_SECTION_COLORS[(tab.tab_id - 1) % len(ONENOTE_SECTION_COLORS)]

    def _create_tab_engine(self) -> Any:
        if self._engine_factory is not None:
            return self._engine_factory()
        return PhonoodleEngine(sample_rate=48000, block_frames=480)

    @staticmethod
    def _is_engine_running(engine: Any) -> bool:
        if engine is None:
            return False
        if hasattr(engine, "is_running"):
            try:
                return bool(engine.is_running)
            except Exception:
                pass
        try:
            return bool(engine.get_engine_stats().running)
        except Exception:
            return False

    def _close_tab_engine(self, tab: WorkflowTabState) -> None:
        eng = tab.engine
        if eng is None or not tab.owns_engine:
            return
        if any(t is not tab and t.engine is eng for t in self._tabs):
            return
        try:
            eng.close()
        except Exception:
            pass

    def _sync_tab_visual(self, idx: int, force: bool = False) -> None:
        if not (0 <= idx < len(self._tabs)) or not hasattr(self, "workflow_tabs"):
            return
        tab = self._tabs[idx]
        running = self._is_engine_running(tab.engine)
        if force or tab._icon_running_state != running:
            tab._icon_running_state = running
            accent = self._tab_accent_color(tab)
            self.workflow_tabs.setTabIcon(idx, workflow_tab_icon(accent, 14, running=running))

    def _refresh_tab_title(self, idx: int) -> None:
        if 0 <= idx < len(self._tabs):
            tab = self._tabs[idx]
            self.workflow_tabs.setTabText(idx, tab.display_title())
            self._sync_tab_visual(idx)
            if idx == self.workflow_tabs.currentIndex():
                self._sync_window_title()

    def _sync_window_title(self) -> None:
        tab = self._active_tab()
        self.setWindowTitle(f"{tab.display_title()} — Phonoodle Studio")

    def _on_canvas_workspace_modified(self) -> None:
        if not self._switching_tabs and not self._restoring_cache:
            idx = self.workflow_tabs.currentIndex()
            if 0 <= idx < len(self._tabs) and not self._tabs[idx].dirty:
                self._tabs[idx].dirty = True
                self._refresh_tab_title(idx)
        self.schedule_cache_save()

    def _on_workflow_tab_changed(self, new_idx: int) -> None:
        if not (0 <= new_idx < len(self._tabs)):
            return
        if not self._restoring_cache:
            for prev in self._tabs:
                if prev.tab_id == self._active_tab_id:
                    prev.view_state = self.canvas.get_view_state()
                    break
        tab = self._tabs[new_idx]
        self._active_tab_id = tab.tab_id
        self._switching_tabs = True
        try:
            self.project = tab.project
            self.project_path = tab.file_path
            if tab.engine is None:
                tab.engine = self._create_tab_engine()
                tab.owns_engine = True
            self.engine = tab.engine
            self.canvas.project = self.project
            self.canvas.rebuild_from_project()
            self.canvas.update_catalog(self._devices, self._processes)
            self.canvas.set_view_state(
                tab.view_state
                if tab.view_state is not None
                else {"center_x": 260.0, "center_y": 180.0, "zoom": 1.0}
            )
            self.bottom_panel.update_connections(self.project.nodes, self.project.connections)
            self._sync_run_button(self._is_engine_running(self.engine))
            self._sync_tab_visual(new_idx)
            self._refresh_active_tab_telemetry()
            self._sync_window_title()
            self._update_undo_redo_buttons()
        finally:
            self._switching_tabs = False
        if not self._restoring_cache:
            self.schedule_cache_save()

    def _on_workflow_tab_moved(self, from_idx: int, to_idx: int) -> None:
        if 0 <= from_idx < len(self._tabs) and 0 <= to_idx < len(self._tabs):
            tab = self._tabs.pop(from_idx)
            self._tabs.insert(to_idx, tab)
            if not self._restoring_cache:
                self.schedule_cache_save()

    def _begin_tab_rename(self, idx: int) -> None:
        if not (0 <= idx < len(self._tabs)):
            return
        if self._tab_rename_editor is not None and isValid(self._tab_rename_editor):
            self._tab_rename_editor.cancelled = True
            self._tab_rename_editor.deleteLater()
            self._tab_rename_editor = None

        tab = self._tabs[idx]
        target_tab_id = tab.tab_id
        editor = _TabRenameLineEdit(tab.base_title(), self.workflow_tabs)
        editor.setGeometry(self.workflow_tabs.tabRect(idx).adjusted(22, 3, -24, -4))
        editor.setStyleSheet(
            "background-color: #161616; color: #FFFFFF; border: 1px solid #32A6FF; "
            "border-radius: 4px; padding: 0px 4px; font-size: 12px;"
        )
        self._tab_rename_editor = editor
        done = False

        def _commit() -> None:
            nonlocal done
            if done:
                return
            done = True
            cancelled = editor.cancelled
            new_text = editor.text()
            if self._tab_rename_editor is editor:
                self._tab_rename_editor = None
            if isValid(editor):
                editor.hide()
                editor.deleteLater()
            if cancelled:
                return
            for i, t in enumerate(self._tabs):
                if t.tab_id == target_tab_id:
                    self.rename_workflow_tab(i, new_text)
                    break

        editor.commit_fn = _commit
        editor.returnPressed.connect(_commit)
        editor.editingFinished.connect(_commit)
        editor.show()
        editor.raise_()
        editor.selectAll()
        editor.setFocus()

    def rename_workflow_tab(self, idx: int, new_name: str) -> bool:
        if not (0 <= idx < len(self._tabs)):
            return False
        tab = self._tabs[idx]
        clean = new_name.strip().replace("/", "_").replace("\\", "_")
        if not clean or clean == tab.base_title():
            return False
        if tab.file_path is not None:
            target = tab.file_path.with_name(f"{clean}{tab.file_path.suffix}")
            if target != tab.file_path:
                if target.exists():
                    QMessageBox.warning(
                        self,
                        "Rename Workflow",
                        f"A workflow file named '{target.name}' already exists.",
                    )
                    return False
                if tab.file_path.is_file():
                    tab.file_path.rename(target)
                tab.file_path = target
                if idx == self.workflow_tabs.currentIndex():
                    self.project_path = target
        tab.title = clean
        self._refresh_tab_title(idx)
        self.schedule_cache_save()
        if tab.file_path is not None and self._persist_cache:
            self._cache_dirty = True
            self.save_workspace_cache()
        return True

    def _add_workflow_tab_item(self, tab: WorkflowTabState) -> int:
        accent = self._tab_accent_color(tab)
        running = self._is_engine_running(tab.engine)
        tab._icon_running_state = running
        idx = self.workflow_tabs.addTab(workflow_tab_icon(accent, 14, running=running), tab.display_title())
        close_btn = QToolButton(self.workflow_tabs)
        close_btn.setObjectName("TerminalCloseButton")
        close_btn.setText("×")
        close_btn.setFixedSize(16, 16)
        close_btn.setStyleSheet("padding: 0px; margin: 0px; font-size: 13px;")
        close_btn.setToolTip("Close Workflow")
        close_btn.clicked.connect(lambda _=False, t=tab: self._close_tab_by_id(t.tab_id))
        self.workflow_tabs.setTabButton(idx, QTabBar.ButtonPosition.RightSide, close_btn)
        return idx

    def _rebuild_workflow_tab_bar(self, active_idx: int) -> None:
        self.workflow_tabs.blockSignals(True)
        self.workflow_tabs.begin_batch()
        try:
            while self.workflow_tabs.count() > 0:
                self.workflow_tabs.removeTab(0)
            for tab in self._tabs:
                self._add_workflow_tab_item(tab)
            if 0 <= active_idx < len(self._tabs):
                self.workflow_tabs.setCurrentIndex(active_idx)
        finally:
            self.workflow_tabs.end_batch()
            self.workflow_tabs.blockSignals(False)

    def _close_tab_by_id(self, tab_id: int) -> None:
        for i, t in enumerate(self._tabs):
            if t.tab_id == tab_id:
                self.close_workflow_tab(i)
                return

    def _next_untitled_workflow_title(self, exclude_tab: Optional[WorkflowTabState] = None) -> str:
        existing = {
            t.base_title().strip()
            for t in self._tabs
            if t is not exclude_tab
        }
        if "Untitled Workflow" not in existing and "Untitled Workflow 1" not in existing:
            return "Untitled Workflow"
        n = 2
        while f"Untitled Workflow {n}" in existing:
            n += 1
        return f"Untitled Workflow {n}"

    def new_project_tab(self) -> int:
        self._next_tab_seq += 1
        proj = ProjectModel()
        title = self._next_untitled_workflow_title()
        tab = WorkflowTabState(
            tab_id=self._next_tab_seq,
            title=title,
            project=proj,
            dirty=False,
            engine=self._create_tab_engine(),
            owns_engine=True,
        )
        self._tabs.append(tab)
        new_idx = self._add_workflow_tab_item(tab)
        self.workflow_tabs.setCurrentIndex(new_idx)
        if not self._restoring_cache:
            self.schedule_cache_save()
        return new_idx

    def close_workflow_tab(self, idx: int) -> None:
        if not (0 <= idx < len(self._tabs)):
            return
        if len(self._tabs) == 1:
            self.new_project()
            return
        removed = self._tabs.pop(idx)
        self.workflow_tabs.removeTab(idx)
        self._close_tab_engine(removed)
        self._sync_window_title()
        if not self._restoring_cache:
            self.schedule_cache_save()

    def select_all_action(self) -> None:
        fw = QApplication.focusWidget()
        if isinstance(fw, QLineEdit):
            fw.selectAll()
            return
        self.canvas.select_all_nodes()

    def _update_undo_redo_buttons(self) -> None:
        if self._closing or not hasattr(self, "canvas") or not isValid(self.canvas) or not isValid(self.canvas.undo_stack):
            return
        stack = self.canvas.undo_stack
        self.btn_undo.setEnabled(stack.canUndo())
        self.btn_redo.setEnabled(stack.canRedo())
        undo_txt = stack.undoText()
        redo_txt = stack.redoText()
        self.btn_undo.setToolTip(f"Undo {undo_txt} (Ctrl+Z)" if undo_txt else "Undo (Ctrl+Z)")
        self.btn_redo.setToolTip(f"Redo {redo_txt} (Ctrl+Y)" if redo_txt else "Redo (Ctrl+Y)")

    # ----- Engine / Catalog -----

    def _has_named_app_capture(self) -> bool:
        return any(
            node.node_type == NodeType.APP_CAPTURE
            and (bool(node.process_name.strip()) or node.pid > 0)
            for tab in self._tabs
            for node in tab.project.nodes.values()
        )

    def _log_process_binding_changes(
        self,
        tab_title: str,
        changes: List[Tuple[Any, int, int]],
    ) -> None:
        by_pid = {p.pid: p for p in self._processes}
        for node, old_pid, new_pid in changes:
            if node.pid > 0 and new_pid == node.capture_pid and new_pid != node.pid:
                child = by_pid.get(new_pid)
                child_desc = (
                    f"'{child.exe_name}' (PID {new_pid})"
                    if child is not None
                    else f"PID {new_pid}"
                )
                self.bottom_panel.append_log(
                    "INFO",
                    f"Bound WASAPI capture to active child {child_desc} for '{node.process_name}' (PID {node.pid}, {tab_title}).",
                )
            elif new_pid:
                cap_suffix = (
                    f" -> audio child PID {node.capture_pid}"
                    if node.capture_pid and node.capture_pid != new_pid
                    else ""
                )
                action = (
                    f"Reconnected to PID {new_pid}{cap_suffix}"
                    if old_pid == 0
                    else f"Rebound (PID {old_pid} -> {new_pid}{cap_suffix})"
                )
                self.bottom_panel.append_log(
                    "INFO",
                    f"{action} for '{node.process_name}' ({tab_title}).",
                )
            elif old_pid:
                self.bottom_panel.append_log(
                    "WARN",
                    f"Waiting for '{node.process_name}' to launch (previous PID {old_pid} exited, {tab_title}).",
                )

    def _resolve_app_capture_across_tabs(
        self, log_reconnections: bool = True
    ) -> List[WorkflowTabState]:
        changed_tabs: List[WorkflowTabState] = []
        for tab in self._tabs:
            changes = resolve_project_process_bindings(tab.project, self._processes)
            if changes:
                if log_reconnections:
                    self._log_process_binding_changes(tab.base_title(), changes)
                changed_tabs.append(tab)
        return changed_tabs

    def _resync_running_tabs(self, tabs: List[WorkflowTabState]) -> None:
        active_tab = self._active_tab()
        for tab in tabs:
            if not self._is_engine_running(tab.engine):
                continue
            if tab is active_tab:
                self.sync_graph_to_engine()
            elif tab.engine is not None:
                ok, err = tab.engine.apply_graph(tab.project.to_engine_payload())
                if not ok and err:
                    self.bottom_panel.append_log(
                        "ERROR", f"Graph sync error ({tab.base_title()}): {err}"
                    )

    def _refresh_devices_catalog(self) -> None:
        self._devices = self.engine.enumerate_devices()
        self._last_device_seq = self.engine.device_change_seq()
        avail_ids = {d.id for d in self._devices}
        for tab in self._tabs:
            for node in tab.project.nodes.values():
                if node.device_id:
                    node.device_available = node.device_id in avail_ids
        self.left_panel.set_devices(self._devices)
        self.canvas.update_catalog(self._devices, self._processes)
        self.bottom_panel.update_devices_table(self._devices)
        self.bottom_panel.push_native_logs(self.engine.poll_logs())

    def _ensure_processes_populated(self) -> None:
        if self._closing or self._processes_loaded or self.engine is None:
            return
        self._processes = self.engine.enumerate_processes()
        self._last_proc_poll_ts = time.monotonic()
        self._processes_loaded = True
        changed_tabs = self._resolve_app_capture_across_tabs(log_reconnections=True)
        self.left_panel.set_processes(self._processes)
        self.canvas.update_catalog(self._devices, self._processes)
        self._resync_running_tabs(changed_tabs)

    def refresh_devices_and_processes(self, log_feedback: bool = False) -> None:
        self._devices = self.engine.enumerate_devices()
        self._processes = self.engine.enumerate_processes()
        self._last_device_seq = self.engine.device_change_seq()
        self._last_proc_poll_ts = time.monotonic()
        self._processes_loaded = True

        avail_ids = {d.id for d in self._devices}
        resync_tabs: List[WorkflowTabState] = []
        for tab in self._tabs:
            tab_changed = False
            for node in tab.project.nodes.values():
                if node.device_id:
                    now_avail = node.device_id in avail_ids
                    if node.device_available != now_avail:
                        tab_changed = True
                    node.device_available = now_avail
            proc_changes = resolve_project_process_bindings(tab.project, self._processes)
            if proc_changes:
                tab_changed = True
                self._log_process_binding_changes(tab.base_title(), proc_changes)
            if tab_changed and self._is_engine_running(tab.engine):
                resync_tabs.append(tab)

        self.left_panel.set_devices(self._devices)
        self.left_panel.set_processes(self._processes)
        self.canvas.update_catalog(self._devices, self._processes)
        self.bottom_panel.update_devices_table(self._devices)
        self.bottom_panel.push_native_logs(self.engine.poll_logs())
        self._resync_running_tabs(resync_tabs)
        if log_feedback:
            self.show_transient_status("Refreshed", 1.0)
            audio_active = sum(1 for p in self._processes if p.has_audio_session)
            self.bottom_panel.append_log(
                "INFO",
                f"Refreshed {len(self._devices)} audio devices and {len(self._processes)} processes ({audio_active} with active audio sessions).",
            )

    def _on_run_button_clicked(self) -> None:
        self._toggle_engine(not self.act_engine_toggle.isChecked())

    def _sync_run_button(self, running: bool) -> None:
        self.act_engine_toggle.blockSignals(True)
        self.act_engine_toggle.setChecked(running)
        self.act_engine_toggle.setIcon(ui_icon("stop" if running else "play", 16))
        self.act_engine_toggle.setText("Stop Audio Engine" if running else "Start Audio Engine")
        self.act_engine_toggle.blockSignals(False)

        self.btn_engine.setIcon(ui_icon("stop_btn" if running else "play_btn", 12))
        self.btn_engine.setText(" Stop" if running else " Run")
        self.btn_engine.setProperty("running", running)
        self.btn_engine.style().unpolish(self.btn_engine)
        self.btn_engine.style().polish(self.btn_engine)

    def start_engine(self) -> None:
        idx = self.workflow_tabs.currentIndex()
        tab = self._active_tab()
        eng = tab.engine
        if eng is not None and eng.start():
            if self._has_named_app_capture():
                if not self._processes_loaded or (time.monotonic() - self._last_proc_poll_ts) >= 0.25:
                    self._processes = self.engine.enumerate_processes()
                    self._last_proc_poll_ts = time.monotonic()
                    self._processes_loaded = True
                    self.left_panel.set_processes(self._processes)
                changes = resolve_project_process_bindings(tab.project, self._processes)
                if changes:
                    self._log_process_binding_changes(tab.base_title(), changes)
                    self.canvas.update_catalog(self._devices, self._processes)
            self._sync_run_button(True)
            self.sync_graph_to_engine()
            self._sync_tab_visual(idx, force=True)
            self._refresh_active_tab_telemetry()
            self.bottom_panel.append_log("INFO", f"Real-time audio engine started ({tab.base_title()}).")
        else:
            self._sync_run_button(False)
            self._sync_tab_visual(idx, force=True)
            self.bottom_panel.append_log("ERROR", f"Failed to start audio engine ({tab.base_title()}).")

    def stop_engine(self) -> None:
        idx = self.workflow_tabs.currentIndex()
        tab = self._active_tab()
        if tab.engine is not None:
            tab.engine.stop()
        self._sync_run_button(False)
        self._sync_tab_visual(idx, force=True)
        self.canvas.update_meters({})
        self._refresh_active_tab_telemetry()
        self.bottom_panel.append_log("INFO", f"Audio engine stopped ({tab.base_title()}).")

    def _toggle_engine(self, checked: bool) -> None:
        if checked:
            self.start_engine()
        else:
            self.stop_engine()

    def sync_graph_to_engine(self) -> None:
        ok, err = self.engine.apply_graph(self.project.to_engine_payload())
        if not ok and err:
            self.bottom_panel.append_log("ERROR", f"Graph sync error: {err}")
        self.bottom_panel.update_connections(self.project.nodes, self.project.connections)

    def _on_add_node_from_palette(self, node_type_val: int, kwargs: dict) -> None:
        center = self.canvas.mapToScene(self.canvas.viewport().rect().center())
        self.canvas.add_node_action(NodeType(node_type_val), scene_pos=center, **kwargs)

    def _on_float_param_changed(self, node_id: int, param: str, val: float) -> None:
        if not self.engine.set_float_param(node_id, param, val):
            self.sync_graph_to_engine()

    def _on_int_param_changed(self, node_id: int, param: str, val: int) -> None:
        if not self.engine.set_int_param(node_id, param, val):
            self.sync_graph_to_engine()

    def _on_validation_error(self, msg: str) -> None:
        self.show_transient_status(msg, 2.5)
        self.bottom_panel.append_log("WARN", msg)

    def show_transient_status(self, text: str, duration_sec: float = 1.0) -> None:
        """Display temporary status text in place of engine stats for duration_sec seconds."""
        self._transient_status_until = time.monotonic() + duration_sec
        if hasattr(self, "lbl_status_engine"):
            self.lbl_status_engine.setText(text)
        QTimer.singleShot(int(duration_sec * 1000) + 50, self._refresh_active_tab_telemetry)

    def _refresh_active_tab_telemetry(self) -> None:
        if not hasattr(self, "lbl_status_engine"):
            return
        stats = None
        if self.engine is not None:
            stats = self.engine.get_engine_stats()
            meters = self.engine.get_node_meters()
            self.canvas.update_meters(meters)
            if self.bottom_dock.isVisible():
                self.bottom_panel.update_telemetry(stats, self.project.nodes, meters)

        if hasattr(self, "_transient_status_until") and time.monotonic() < self._transient_status_until:
            return

        if stats is None:
            return

        state = "Running" if stats.running else "Stopped"
        bg_running = sum(
            1
            for t in self._tabs
            if t.tab_id != self._active_tab_id and self._is_engine_running(t.engine)
        )
        bg_suffix = f"  •  {bg_running} bg tab{'s' if bg_running != 1 else ''} running" if bg_running > 0 else ""
        status_text = (
            f"Engine {state}  •  {stats.sample_rate} Hz  •  {stats.active_nodes} nodes  •  Blocks: {stats.processed_blocks}{bg_suffix}"
        )
        if self.lbl_status_engine.text() != status_text:
            self.lbl_status_engine.setText(status_text)

    def _poll_engine_telemetry(self) -> None:
        if self.isMinimized():
            return
        seq = self.engine.device_change_seq()
        if seq != self._last_device_seq:
            self.refresh_devices_and_processes()
            self.bottom_panel.append_log("INFO", "Windows audio device change detected; catalog updated.")
        elif (
            self._has_named_app_capture()
            and (time.monotonic() - self._last_proc_poll_ts) >= 1.5
        ):
            self._last_proc_poll_ts = time.monotonic()
            self._processes = self.engine.enumerate_processes()
            changed_tabs = self._resolve_app_capture_across_tabs(log_reconnections=True)
            if changed_tabs:
                self.left_panel.set_processes(self._processes)
                self.canvas.update_catalog(self._devices, self._processes)
                self._resync_running_tabs(changed_tabs)

        self._refresh_active_tab_telemetry()
        seen_engines = set()
        for idx, tab in enumerate(self._tabs):
            eng = tab.engine
            if eng is not None and id(eng) not in seen_engines:
                seen_engines.add(id(eng))
                logs = eng.poll_logs()
                if logs:
                    self.bottom_panel.push_native_logs(logs)
            self._sync_tab_visual(idx)

    # ----- Project Cache & Persistence -----

    def schedule_cache_save(self) -> None:
        if not self._restoring_cache and self._persist_cache:
            self._cache_dirty = True
            self._cache_timer.start()

    @staticmethod
    def _restore_cached_file_path(raw_path: Any) -> Optional[Path]:
        if not isinstance(raw_path, str) or not raw_path.strip():
            return None
        candidate = Path(raw_path.strip())
        if candidate.is_file() or candidate.parent.is_dir():
            return candidate
        return None

    def save_workspace_cache(self) -> None:
        if not self._persist_cache:
            return
        try:
            if self.cache_path.is_file():
                try:
                    existing = self.cache_path.read_text(encoding="utf-8")
                    if '"nodes": []' not in existing and self.project.nodes:
                        bak = self.cache_path.with_suffix(".bak.json")
                        bak.write_text(existing, encoding="utf-8")
                except OSError:
                    pass
            active_idx = self.workflow_tabs.currentIndex()
            if not (0 <= active_idx < len(self._tabs)):
                active_idx = 0
            active_tab = self._tabs[active_idx]
            active_tab.project = self.project
            active_tab.file_path = self.project_path
            active_view = self.canvas.get_view_state()
            active_tab.view_state = dict(active_view)

            data = self.project.to_project_dict()
            data["viewport"] = active_view
            data["workflow_title"] = active_tab.title
            data["project_path"] = (
                str(active_tab.file_path) if active_tab.file_path is not None else None
            )
            data["dirty"] = bool(active_tab.dirty)
            data["active_tab_index"] = int(active_idx)
            data["tabs"] = [
                {
                    "title": t.title,
                    "file_path": str(t.file_path) if t.file_path is not None else None,
                    "dirty": bool(t.dirty),
                    "view_state": t.view_state,
                    "project": t.project.to_project_dict(),
                }
                for t in self._tabs
            ]
            data["ui"] = self._collect_ui_state()
            self.cache_path.parent.mkdir(parents=True, exist_ok=True)
            self.cache_path.write_text(json.dumps(data, indent=2), encoding="utf-8")
            self._baseline_ui_state = dict(data["ui"])
            self._cache_dirty = False
        except OSError as exc:
            self.bottom_panel.append_log("WARN", f"Failed to write workspace cache: {exc}")

    def load_workspace_cache(self) -> bool:
        if not self.cache_path.is_file():
            return False
        self._restoring_cache = True
        try:
            avail_ids = {d.id for d in self._devices}
            raw = json.loads(self.cache_path.read_text(encoding="utf-8"))
            vp = raw.get("viewport")
            raw_tabs = raw.get("tabs")
            missing: List[Any] = []

            if isinstance(raw_tabs, list) and raw_tabs:
                restored_tabs: List[WorkflowTabState] = []
                for pos_idx, entry in enumerate(raw_tabs):
                    if not isinstance(entry, dict):
                        continue
                    proj = ProjectModel()
                    proj_dict = entry.get("project")
                    if not isinstance(proj_dict, dict):
                        proj_dict = raw
                    tab_missing = proj.load_project_dict(proj_dict, available_device_ids=avail_ids)
                    rest_path = self._restore_cached_file_path(entry.get("file_path"))
                    raw_title = entry.get("title")
                    title = (
                        raw_title.strip()
                        if isinstance(raw_title, str) and raw_title.strip()
                        else f"Untitled Workflow {pos_idx + 1}"
                    )
                    vp_raw = entry.get("view_state")
                    tab_vp = dict(vp_raw) if isinstance(vp_raw, dict) else None
                    tab_dirty = bool(entry.get("dirty", False)) and rest_path is not None
                    self._next_tab_seq += 1
                    restored_tabs.append(
                        WorkflowTabState(
                            tab_id=self._next_tab_seq,
                            title=title,
                            project=proj,
                            file_path=rest_path,
                            dirty=tab_dirty,
                            view_state=tab_vp,
                        )
                    )
                    missing.extend(tab_missing)

                if restored_tabs:
                    try:
                        active_idx = int(raw.get("active_tab_index", 0))
                    except (TypeError, ValueError):
                        active_idx = 0
                    active_idx = max(0, min(len(restored_tabs) - 1, active_idx))
                    prev_tabs = list(self._tabs)
                    prev_active_eng = prev_tabs[0].engine if prev_tabs else self.engine
                    prev_active_owns = prev_tabs[0].owns_engine if prev_tabs else self._owns_engine
                    for i, rtab in enumerate(restored_tabs):
                        if i == active_idx and prev_active_eng is not None:
                            rtab.engine = prev_active_eng
                            rtab.owns_engine = prev_active_owns
                        else:
                            # Defer C++ engine creation for inactive tabs until activated
                            rtab.engine = None
                            rtab.owns_engine = True
                    self._tabs = restored_tabs
                    for old_t in prev_tabs[1:]:
                        self._close_tab_engine(old_t)
                    self._rebuild_workflow_tab_bar(active_idx)
                    active_tab = self._tabs[active_idx]
                    self._active_tab_id = active_tab.tab_id
                    self.project = active_tab.project
                    self.project_path = active_tab.file_path
                    self.engine = active_tab.engine
                    self.canvas.project = self.project
                    if active_tab.view_state is None and isinstance(vp, dict):
                        active_tab.view_state = dict(vp)
                    vp = active_tab.view_state
                else:
                    missing = self.project.load_project_dict(raw, available_device_ids=avail_ids)
            else:
                missing = self.project.load_project_dict(raw, available_device_ids=avail_ids)
                rest_path = self._restore_cached_file_path(raw.get("project_path"))
                self.project_path = rest_path
                idx = self.workflow_tabs.currentIndex()
                if 0 <= idx < len(self._tabs):
                    saved_title = raw.get("workflow_title")
                    if isinstance(saved_title, str) and saved_title.strip():
                        self._tabs[idx].title = saved_title.strip()
                    self._tabs[idx].file_path = rest_path
                    self._tabs[idx].dirty = bool(raw.get("dirty", False)) and rest_path is not None
                    self._tabs[idx].view_state = dict(vp) if isinstance(vp, dict) else None

            if self._has_named_app_capture():
                self._processes = self.engine.enumerate_processes()
                self._last_proc_poll_ts = time.monotonic()
                self._processes_loaded = True
                self.left_panel.set_processes(self._processes)
                self._resolve_app_capture_across_tabs(log_reconnections=True)
            self.canvas.rebuild_from_project()
            self.canvas.update_catalog(self._devices, self._processes)
            if isinstance(vp, dict):
                self.canvas.set_view_state(vp)
            ui_state = raw.get("ui")
            if isinstance(ui_state, dict):
                self._restore_ui_state(ui_state)
            self.sync_graph_to_engine()
            self._sync_run_button(self._is_engine_running(self.engine))
            for i in range(len(self._tabs)):
                self._refresh_tab_title(i)
            self._sync_window_title()
            self._update_undo_redo_buttons()
            if missing:
                self.bottom_panel.append_log(
                    "WARN",
                    f"Restored cache with {len(missing)} unavailable device binding(s) preserved.",
                )
            if self.project.nodes:
                self.bottom_panel.append_log(
                    "INFO",
                    f"Restored {len(self.project.nodes)} node(s) from workspace cache.",
                )
            return True
        except Exception as exc:
            self.bottom_panel.append_log("WARN", f"Failed to restore workspace cache: {exc}")
            return False
        finally:
            self._restoring_cache = False

    def new_project(self) -> None:
        self._switching_tabs = True
        try:
            self.project.clear()
            self.project_path = None
            idx = self.workflow_tabs.currentIndex()
            if 0 <= idx < len(self._tabs):
                self._tabs[idx].file_path = None
                self._tabs[idx].title = self._next_untitled_workflow_title(exclude_tab=self._tabs[idx])
                self._tabs[idx].dirty = False
                self._tabs[idx].view_state = None
                self._refresh_tab_title(idx)
            self.canvas.rebuild_from_project()
            self.canvas.set_view_state({"center_x": 260.0, "center_y": 180.0, "zoom": 1.0})
            self.sync_graph_to_engine()
            self._cache_dirty = True
            self.save_workspace_cache()
        finally:
            self._switching_tabs = False

    def _save_to_path(self, target: Path) -> None:
        self.project_path = target
        vp = self.canvas.get_view_state()
        extra = {
            "ds": {
                "scale": float(vp.get("zoom", 1.0)),
                "offset": [float(vp.get("center_x", 0.0)), float(vp.get("center_y", 0.0))],
            },
            "viewport": vp,
        }
        self.project.save_file(target, extra=extra)
        idx = self.workflow_tabs.currentIndex()
        if 0 <= idx < len(self._tabs):
            self._tabs[idx].file_path = target
            self._tabs[idx].dirty = False
            self._refresh_tab_title(idx)
        self.show_transient_status(f"Saved {target.name}", 1.0)
        if self._persist_cache:
            self._cache_dirty = True
            self.save_workspace_cache()

    def save_project(self) -> None:
        if self.project_path is None:
            self.save_project_as_dialog()
            return
        self._save_to_path(self.project_path)

    def save_project_as_dialog(self) -> None:
        default_name = f"{self._active_tab().base_title()}.json"
        path, selected_filter = QFileDialog.getSaveFileName(
            self,
            "Save Phonoodle Workflow",
            default_name,
            "Phonoodle Workflow (*.json);;Phonoodle Legacy (*.aflow)",
        )
        if not path:
            return
        if not path.lower().endswith((".json", ".aflow")):
            path += ".aflow" if "*.aflow" in selected_filter else ".json"
        self._save_to_path(Path(path))

    def open_project_dialog(self) -> None:
        path, _ = QFileDialog.getOpenFileName(
            self,
            "Open Phonoodle Workflow",
            "",
            "Phonoodle Workflows (*.json *.aflow);;JSON Files (*.json);;Phonoodle Legacy (*.aflow)",
        )
        if path:
            self.load_project_path(Path(path))

    def load_project_path(self, path: Path) -> None:
        self._switching_tabs = True
        try:
            self._devices = self.engine.enumerate_devices()
            avail_ids = {d.id for d in self._devices}
            raw = json.loads(path.read_text(encoding="utf-8"))
            missing = self.project.load_project_dict(raw, available_device_ids=avail_ids)
            self.project_path = path
            idx = self.workflow_tabs.currentIndex()
            if 0 <= idx < len(self._tabs):
                self._tabs[idx].file_path = path
                self._tabs[idx].dirty = False
                self._refresh_tab_title(idx)
            if self._has_named_app_capture():
                self._processes = self.engine.enumerate_processes()
                self._last_proc_poll_ts = time.monotonic()
                self._processes_loaded = True
                self.left_panel.set_processes(self._processes)
                self._resolve_app_capture_across_tabs(log_reconnections=True)
            self.canvas.rebuild_from_project()
            self.canvas.update_catalog(self._devices, self._processes)
            extra = raw.get("extra") if isinstance(raw.get("extra"), dict) else {}
            vp = extra.get("viewport") if isinstance(extra.get("viewport"), dict) else raw.get("viewport")
            if vp is None and isinstance(extra.get("ds"), dict):
                ds = extra["ds"]
                off = ds.get("offset")
                if isinstance(off, list) and len(off) >= 2:
                    vp = {
                        "center_x": float(off[0]),
                        "center_y": float(off[1]),
                        "zoom": float(ds.get("scale", 1.0)),
                    }
            if isinstance(vp, dict):
                self.canvas.set_view_state(vp)
            self.sync_graph_to_engine()
            if self._persist_cache:
                self._cache_dirty = True
                self.save_workspace_cache()
        finally:
            self._switching_tabs = False

        if missing:
            details = "\n".join(f"- #{m.id} {m.display_title()}: {m.device_name or m.device_id}" for m in missing)
            self.bottom_panel.append_log("WARN", f"Missing devices in loaded project (preserved without fallback): {len(missing)}")
            QMessageBox.warning(
                self,
                "Unavailable Audio Devices",
                "The following saved audio devices are currently unavailable.\n"
                "Original device bindings have been preserved and were NOT replaced:\n\n" + details,
            )

    def eventFilter(self, obj, event) -> bool:  # noqa: N802
        if self._closing:
            return super().eventFilter(obj, event)
        etype = event.type()
        if etype == QEvent.Type.MouseButtonPress:
            if not isinstance(obj, QWidget):
                return super().eventFilter(obj, event)

            if hasattr(self, "canvas"):
                open_cmb, open_popup = self.canvas._find_open_combo()
                if open_cmb is not None:
                    is_canvas_or_popup = False
                    cur = obj
                    while cur is not None:
                        if (
                            cur is self.canvas
                            or cur is self.canvas.viewport()
                            or cur is open_cmb
                            or cur is open_popup
                        ):
                            is_canvas_or_popup = True
                            break
                        cur = cur.parent() if hasattr(cur, "parent") else None

                    gpos = event.globalPosition().toPoint() if hasattr(event, "globalPosition") else None
                    if not is_canvas_or_popup and gpos is not None:
                        from phonoodle.ui.canvas import _is_global_pos_on_combo, _is_global_pos_on_popup
                        if _is_global_pos_on_combo(self.canvas, open_cmb, gpos) or _is_global_pos_on_popup(self.canvas, open_cmb, gpos):
                            is_canvas_or_popup = True

                    if not is_canvas_or_popup:
                        self.canvas.hide_open_popups(gpos)

            ed = self._tab_rename_editor
            if ed is not None and isValid(ed):
                gpos = event.globalPosition().toPoint() if hasattr(event, "globalPosition") else None
                if gpos is None or not ed.rect().contains(ed.mapFromGlobal(gpos)):
                    if ed.commit_fn is not None:
                        ed.commit_fn()
        elif obj is getattr(self, "btn_win_close", None) and etype in (
            QEvent.Type.Enter,
            QEvent.Type.Leave,
        ):
            if etype == QEvent.Type.Enter:
                self._set_hovered_caption_btn(self.btn_win_close)
            elif self._hovered_caption_btn is self.btn_win_close:
                # Only clear if cursor is genuinely outside close button bounds
                gpos = self.mapFromGlobal(self.cursor().pos())
                if not self._caption_btn_for_local_pos(gpos.x(), gpos.y()) is self.btn_win_close:
                    self._set_hovered_caption_btn(None)
        elif obj is self and etype == QEvent.Type.Leave:
            if self._hovered_caption_btn is not None:
                cpos = self.cursor().pos()
                lpos = self.mapFromGlobal(cpos)
                keep = False
                if self.isVisible() and not self._is_window_minimized():
                    if self._caption_btn_for_local_pos(lpos.x(), lpos.y()) is self._hovered_caption_btn:
                        if sys.platform == "win32":
                            try:
                                dpr = max(1.0, float(self.devicePixelRatioF()))
                                rc = wintypes.RECT()
                                hwnd = int(self.winId())
                                if _user32.GetWindowRect(hwnd, ctypes.byref(rc)):
                                    pt = wintypes.POINT(
                                        max(rc.left, min(rc.right - 1, int(round(cpos.x() * dpr)))),
                                        max(rc.top, min(rc.bottom - 1, int(round(cpos.y() * dpr)))),
                                    )
                                    keep = _user32.WindowFromPoint(pt) == hwnd
                            except Exception:
                                keep = False
                        else:
                            keep = True
                if not keep:
                    self._set_hovered_caption_btn(None)
        elif obj is getattr(self, "workflow_tabs", None) and etype == QEvent.Type.Resize:
            if hasattr(self, "_workflow_tab_scroll"):
                self._workflow_tab_scroll.updateGeometry()
                idx = self.workflow_tabs.currentIndex()
                r = self.workflow_tabs.tabRect(idx)
                if r.isValid():
                    self._workflow_tab_scroll.ensureVisible(r.center().x(), r.center().y(), 24, 0)
        elif (
            etype == QEvent.Type.Resize
            and self._ui_ready
            and not self._restoring_cache
            and not self._is_window_minimized()
            and self.isVisible()
        ):
            if obj is self.left_dock and self._palette_visible and self.left_dock.width() > 0:
                self._cached_palette_width = max(200, int(self.left_dock.width()))
                self._on_ui_state_changed()
            elif obj is self.bottom_dock and self._terminal_visible and self.bottom_dock.height() > 0:
                self._cached_terminal_height = max(120, int(self.bottom_dock.height()))
                self._on_ui_state_changed()
        return super().eventFilter(obj, event)

    def _toggle_window_maximized(self) -> None:
        if self.isMaximized():
            self.showNormal()
        else:
            self.showMaximized()
        self._sync_window_max_button()

    def _sync_window_max_button(self) -> None:
        if not hasattr(self, "btn_win_max"):
            return
        is_max = bool(self.isMaximized()) or bool(self.windowState() & Qt.WindowState.WindowMaximized)
        self.btn_win_max.setIcon(ui_icon("win_restore" if is_max else "win_maximize", 11))
        self.btn_win_max.setToolTip("Restore Down" if is_max else "Maximize")

    def _caption_btn_for_local_pos(self, lx: int, ly: int) -> Optional[QToolButton]:
        if not hasattr(self, "btn_win_close"):
            return None
        if lx < 0 or ly < 0 or lx > self.width() or ly > self.height():
            return None
        clamped_x = min(max(0, self.width() - 1), lx)
        clamped_y = min(max(0, self.height() - 1), ly)
        child = self.childAt(clamped_x, clamped_y)
        for btn in (self.btn_win_min, self.btn_win_max, self.btn_win_close):
            if child is btn:
                return btn
        return None

    def _set_hovered_caption_btn(self, target: Optional[QToolButton]) -> None:
        prev = getattr(self, "_hovered_caption_btn", None)
        if prev is target:
            return
        self._hovered_caption_btn = target
        for btn in (
            getattr(self, "btn_win_min", None),
            getattr(self, "btn_win_max", None),
            getattr(self, "btn_win_close", None),
        ):
            if btn is None:
                continue
            active = btn is target
            if bool(btn.property("hovered")) != active:
                btn.setProperty("hovered", active)
                btn.style().unpolish(btn)
                btn.style().polish(btn)
            if btn is getattr(self, "btn_win_close", None):
                btn.setIcon(ui_icon("win_close_hover" if active else "win_close", 11))

    def _sync_win32_corner_preference(self) -> None:
        """Use square corners when maximized so the top-right Close corner spans all screen pixels."""
        if sys.platform != "win32":
            return
        try:
            hwnd = int(self.winId())
            dwmapi = ctypes.windll.dwmapi
            is_max = bool(self.isMaximized()) or bool(self.windowState() & Qt.WindowState.WindowMaximized)
            corner_pref = ctypes.c_int(1 if is_max else 2)  # 1=DWMWCP_DONOTROUND, 2=DWMWCP_ROUND
            dwmapi.DwmSetWindowAttribute(hwnd, 33, ctypes.byref(corner_pref), ctypes.sizeof(corner_pref))
            border_color = ctypes.c_uint(0xFFFFFFFE if is_max else 0x00212426)  # 0xFFFFFFFE=DWMWA_COLOR_NONE
            dwmapi.DwmSetWindowAttribute(hwnd, 34, ctypes.byref(border_color), ctypes.sizeof(border_color))
        except Exception:
            pass

    def _apply_win32_taskbar_icon(self) -> None:
        """Bind native Win32 HICONs, taskbar system menu styles, and DWM frame attributes."""
        if sys.platform != "win32":
            return
        try:
            # Set explicit AppUserModelID so Windows Taskbar binds and groups the window icon cleanly
            try:
                ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("PhonoodleStudio.Phonoodle.1.0")
            except Exception:
                pass

            hwnd = int(self.winId())

            # Keep native taskbar minimize/restore/snap behavior on the frameless HWND
            try:
                GWL_STYLE = -16
                WS_MINIMIZEBOX = 0x00020000
                WS_MAXIMIZEBOX = 0x00010000
                WS_SYSMENU = 0x00080000
                get_long = getattr(_user32, "GetWindowLongPtrW", getattr(_user32, "GetWindowLongW", None))
                set_long = getattr(_user32, "SetWindowLongPtrW", getattr(_user32, "SetWindowLongW", None))
                if get_long and set_long:
                    style = int(get_long(hwnd, GWL_STYLE))
                    new_style = style | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU
                    if new_style != style:
                        set_long(hwnd, GWL_STYLE, new_style)
                        _user32.SetWindowPos(hwnd, 0, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0004 | 0x0020)
            except Exception:
                pass

            self._sync_win32_corner_preference()

            ico_path = os.path.join(get_base_dir(), "assets", "icons", "app_icon.ico")
            if not os.path.exists(ico_path):
                return
            _user32.LoadImageW.restype = wintypes.HANDLE
            _user32.LoadImageW.argtypes = [
                wintypes.HINSTANCE,
                wintypes.LPCWSTR,
                wintypes.UINT,
                ctypes.c_int,
                ctypes.c_int,
                wintypes.UINT,
            ]
            _user32.SendMessageW.argtypes = [
                wintypes.HWND,
                wintypes.UINT,
                wintypes.WPARAM,
                wintypes.LPARAM,
            ]
            _user32.SendMessageW.restype = wintypes.LPARAM

            # Query exact system icon dimensions for this window's current DPI scale
            dpi = 96
            get_dpi = getattr(_user32, "GetDpiForWindow", None)
            if get_dpi:
                get_dpi.argtypes = [wintypes.HWND]
                get_dpi.restype = wintypes.UINT
                dpi = int(get_dpi(hwnd) or 96)
            get_sm_dpi = getattr(_user32, "GetSystemMetricsForDpi", None)
            if get_sm_dpi and dpi:
                get_sm_dpi.argtypes = [ctypes.c_int, wintypes.UINT]
                get_sm_dpi.restype = ctypes.c_int
                cx_big = int(get_sm_dpi(11, dpi) or 32)  # SM_CXICON
                cy_big = int(get_sm_dpi(12, dpi) or 32)  # SM_CYICON
                cx_sm = int(get_sm_dpi(49, dpi) or 16)   # SM_CXSMICON
                cy_sm = int(get_sm_dpi(50, dpi) or 16)   # SM_CYSMICON
            else:
                cx_big = int(_user32.GetSystemMetrics(11) or 32)  # SM_CXICON (32, 40, 48)
                cy_big = int(_user32.GetSystemMetrics(12) or 32)  # SM_CYICON
                cx_sm = int(_user32.GetSystemMetrics(49) or 16)   # SM_CXSMICON (16, 20, 24)
                cy_sm = int(_user32.GetSystemMetrics(50) or 16)   # SM_CYSMICON

            hicon_big = _user32.LoadImageW(None, ico_path, _IMAGE_ICON, cx_big, cy_big, _LR_LOADFROMFILE)
            hicon_small = _user32.LoadImageW(None, ico_path, _IMAGE_ICON, cx_sm, cy_sm, _LR_LOADFROMFILE)
            if not hicon_big:
                hicon_big = _user32.LoadImageW(None, ico_path, _IMAGE_ICON, 0, 0, _LR_LOADFROMFILE)
            if not hicon_small:
                hicon_small = _user32.LoadImageW(None, ico_path, _IMAGE_ICON, 16, 16, _LR_LOADFROMFILE)

            SetClassLongPtr = getattr(_user32, "SetClassLongPtrW", getattr(_user32, "SetClassLongW", None))
            if SetClassLongPtr:
                SetClassLongPtr.argtypes = [wintypes.HWND, ctypes.c_int, ctypes.c_void_p]
                SetClassLongPtr.restype = ctypes.c_void_p
                if hicon_big:
                    SetClassLongPtr(hwnd, -14, hicon_big)
                if hicon_small:
                    SetClassLongPtr(hwnd, -34, hicon_small)

            if hicon_big:
                _user32.SendMessageW(hwnd, _WM_SETICON, _ICON_BIG, hicon_big)
            if hicon_small:
                _user32.SendMessageW(hwnd, _WM_SETICON, _ICON_SMALL, hicon_small)
        except Exception:
            pass

    def nativeEvent(self, eventType, message):  # noqa: N802
        if sys.platform == "win32" and eventType == b"windows_generic_MSG" and message:
            try:
                msg = wintypes.MSG.from_address(int(message))
                if msg.message == _WM_NCHITTEST:
                    hwnd = int(msg.hWnd or self.winId())
                    rc = wintypes.RECT()
                    if _user32.GetWindowRect(hwnd, ctypes.byref(rc)):
                        x = ctypes.c_short(msg.lParam & 0xFFFF).value
                        y = ctypes.c_short((msg.lParam >> 16) & 0xFFFF).value
                        dpr = max(1.0, float(self.devicePixelRatioF()))
                        lx = max(0, min(max(0, self.width() - 1), int((x - rc.left) / dpr)))
                        ly = max(0, min(max(0, self.height() - 1), int((y - rc.top) / dpr)))
                        cap_btn = self._caption_btn_for_local_pos(lx, ly)
                        if cap_btn is not None:
                            self._set_hovered_caption_btn(cap_btn)
                            return True, _HTCLIENT
                        self._set_hovered_caption_btn(None)
                        if not self.isMaximized():
                            b = max(5, int(round(6.0 * dpr)))
                            tb = max(4, int(round(4.0 * dpr)))
                            left = x < rc.left + b
                            right = x >= rc.right - b
                            top = y < rc.top + tb
                            bottom = y >= rc.bottom - b
                            if top and left:
                                return True, _HTTOPLEFT
                            if top and right:
                                return True, _HTTOPRIGHT
                            if bottom and left:
                                return True, _HTBOTTOMLEFT
                            if bottom and right:
                                return True, _HTBOTTOMRIGHT
                            if left:
                                return True, _HTLEFT
                            if right:
                                return True, _HTRIGHT
                            if top:
                                return True, _HTTOP
                            if bottom:
                                return True, _HTBOTTOM
                        if hasattr(self, "top_bar") and self.top_bar.geometry().contains(lx, ly):
                            child = self.childAt(lx, ly)
                            if child in getattr(self, "_title_drag_widgets", ()):
                                return True, _HTCAPTION
                elif msg.message == _WM_MOUSEMOVE:
                    cx = ctypes.c_short(msg.lParam & 0xFFFF).value
                    cy = ctypes.c_short((msg.lParam >> 16) & 0xFFFF).value
                    dpr = max(1.0, float(self.devicePixelRatioF()))
                    lx = int(cx / dpr)
                    ly = int(cy / dpr)
                    cap_btn = self._caption_btn_for_local_pos(lx, ly)
                    self._set_hovered_caption_btn(cap_btn)
                elif msg.message == _WM_MOUSELEAVE:
                    self._set_hovered_caption_btn(None)
                elif msg.message == _WM_LBUTTONDOWN:
                    cx = ctypes.c_short(msg.lParam & 0xFFFF).value
                    cy = ctypes.c_short((msg.lParam >> 16) & 0xFFFF).value
                    dpr = max(1.0, float(self.devicePixelRatioF()))
                    fx = cx / dpr
                    fy = cy / dpr
                    # Handle extreme right/bottom fractional-DPI rounding edge where QPointF.toPoint() hits out-of-bounds
                    if round(fx) >= self.width() or round(fy) >= self.height():
                        cap_btn = self._caption_btn_for_local_pos(int(fx), int(fy))
                        if cap_btn is not None:
                            cap_btn.click()
                            return True, 0
            except Exception:
                pass
        return super().nativeEvent(eventType, message)

    def showEvent(self, event) -> None:  # noqa: N802
        super().showEvent(event)
        if not self._win32_icon_applied:
            self._win32_icon_applied = True
            self._apply_win32_taskbar_icon()
        if not self._shown_once:
            self._shown_once = True
            self._apply_pending_ui_restore(include_maximized=True)
            QTimer.singleShot(0, self._finalize_initial_ui)
        self._sync_win32_corner_preference()
        self._sync_window_max_button()

    def moveEvent(self, event) -> None:  # noqa: N802
        super().moveEvent(event)
        self._on_ui_state_changed()

    def resizeEvent(self, event) -> None:  # noqa: N802
        super().resizeEvent(event)
        self._on_ui_state_changed()

    def changeEvent(self, event) -> None:  # noqa: N802
        super().changeEvent(event)
        if event.type() == QEvent.Type.WindowStateChange:
            self._sync_win32_corner_preference()
            self._sync_window_max_button()
            self._on_ui_state_changed()

    def closeEvent(self, event) -> None:
        if (
            self._ui_ready
            and not self._restoring_cache
            and not self._cache_dirty
            and self._baseline_ui_state is not None
            and self._collect_ui_state() != self._baseline_ui_state
        ):
            self._cache_dirty = True
        self._closing = True
        app = QApplication.instance()
        if isinstance(app, QApplication):
            app.removeEventFilter(self)
        self._poll_timer.stop()
        self._cache_timer.stop()
        if self._cache_dirty:
            self.save_workspace_cache()
        for tab in list(self._tabs):
            if tab.owns_engine and tab.engine is not None:
                try:
                    tab.engine.close()
                except Exception:
                    pass
                tab.engine = None
        super().closeEvent(event)
