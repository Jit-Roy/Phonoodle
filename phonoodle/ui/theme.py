"""Warm Obsidian & Amber-Gold Studio theme palette and Qt stylesheet for Phonoodle."""

from __future__ import annotations

import sys
from pathlib import Path

from phonoodle.engine_bridge import NodeType


def _ui_svg_url(name: str) -> str:
    candidates = []
    if getattr(sys, "frozen", False):
        meipass = getattr(sys, "_MEIPASS", None)
        if meipass:
            candidates.append(Path(meipass) / "assets" / "icons" / "ui" / f"{name}.svg")
        candidates.append(Path(sys.executable).resolve().parent / "assets" / "icons" / "ui" / f"{name}.svg")
    candidates.append(Path(__file__).resolve().parent.parent.parent / "assets" / "icons" / "ui" / f"{name}.svg")
    for p in candidates:
        if p.is_file():
            return str(p).replace("\\", "/")
    return ""


# Brand & Section Accents (Warm Obsidian + Amber + Mint/Rose/Steel category tokens)
ONENOTE_BRAND_PURPLE = "#7719AA"
ONENOTE_BRAND_PLUM = "#80397B"
ONENOTE_BRAND_VIOLET = "#A071EE"
ONENOTE_BRAND_IRIS = "#6462E4"
ONENOTE_BRAND_LAVENDER = "#B49EDE"
ONENOTE_BRAND_DEEP_PLUM = "#5B2D90"

# Subtle workflow tab accent colors (used for minimal status/tab hints)
ONENOTE_SECTION_COLORS = (
    "#E8922D",  # Amber Gold
    "#58B98D",  # Mint Teal
    "#6B9AD9",  # Steel Blue
    "#D9708A",  # Rose Coral
    "#DFB23B",  # Warm Yellow
    "#82B6D8",  # Sky Blue
)

# Warm Obsidian Surfaces
COMFY_BG_COLOR = "#121110"          # Primary window / dark workspace
COMFY_MENU_BG = "#161514"           # Top command chrome, sidebars, dock bars
COMFY_MENU_SECONDARY_BG = "#1E1C1A" # Secondary surface fill
COMFY_SURFACE_PANEL = "#161514"     # Dock panel body
COMFY_SURFACE_CARD = "#23211E"      # Buttons, pills, cards
COMFY_SURFACE_ELEVATED = "#2A2724"  # Node headers, active/hover controls
COMFY_SURFACE_HOVER = "#332F2B"     # Hover state surface
COMFY_INPUT_BG = "#161514"          # Inputs, dropdowns, slider tracks
COMFY_STROKE = "#262421"            # Hairline dividers
COMFY_BORDER = "#35322E"            # Control borders
COMFY_WIDGET_OUTLINE = "#383430"    # Inline widget borders on canvas cards
COMFY_TEXT_PRIMARY = "#F3EFEA"      # Crisp warm white text
COMFY_TEXT_INPUT = "#E4E0DA"        # Body/control foreground
COMFY_TEXT_SECONDARY = "#ACA69E"    # Muted labels
COMFY_TEXT_MUTED = "#7D7770"        # Inactive tabs & subtle metadata

COMFY_ACCENT_AMBER = "#E8922D"      # Primary studio amber highlight
COMFY_ACCENT_AMBER_HOVER = "#F5A03B"
COMFY_ACCENT_BLUE = "#6B9AD9"
COMFY_ACCENT_BLUE_LIGHT = "#82B6D8"
COMFY_ACCENT_AZURE = "#6FA8E8"
COMFY_ACCENT_GREEN = "#58B98D"
COMFY_ACCENT_RED = "#E05A52"
COMFY_ACCENT_GOLD = "#DFB23B"
COMFY_ACCENT_TEAL = "#58B98D"
COMFY_ACCENT_CYAN = "#82B6D8"

# Infinite Patchbay Canvas & Dot-Grid Colors
CANVAS_BG = "#11100F"
CANVAS_GRID_MINOR = "#252320"       # Subtle dot color
CANVAS_GRID_MAJOR = "#2F2C28"

NODE_BG = "#201E1C"
NODE_HEADER_BG = "#282522"
NODE_BORDER = "#33302C"
NODE_SELECTED_BORDER = "#E8922D"    # Amber glow selection border

CATEGORY_COLORS = {
    "source": ("#282522", "#58B98D"),
    "processing": ("#282522", "#D9708A"),
    "output": ("#282522", "#6B9AD9"),
}

CATEGORY_BODY_COLORS = {
    "source": "#201E1C",
    "processing": "#201E1C",
    "output": "#201E1C",
}

# Category-unified pastel accents matching the mockup SVG palette
NODE_ACCENT_COLORS = {
    NodeType.APP_CAPTURE: "#58B98D",
    NodeType.SYSTEM_CAPTURE: "#58B98D",
    NodeType.MIC_INPUT: "#58B98D",
    NodeType.VIRTUAL_INPUT: "#58B98D",
    NodeType.AUDIO_PLAYER: "#58B98D",
    NodeType.VOLUME: "#D9708A",
    NodeType.GAIN: "#D9708A",
    NodeType.MIXER: "#D9708A",
    NodeType.SPLITTER: "#D9708A",
    NodeType.MUTE: "#D9708A",
    NodeType.STEREO_TO_MONO: "#D9708A",
    NodeType.MONO_TO_STEREO: "#D9708A",
    NodeType.CHANNEL_MAP: "#D9708A",
    NodeType.EQUALIZER: "#D9708A",
    NodeType.SPEAKER_OUTPUT: "#6B9AD9",
    NodeType.VIRTUAL_OUTPUT: "#6B9AD9",
    NodeType.FILE_RECORDING: "#6B9AD9",
}

PORT_INPUT_COLOR = "#6FA8E8"
PORT_OUTPUT_COLOR = "#58B98D"
WIRE_IDLE_COLOR = "#82B6D8"
WIRE_ACTIVE_COLOR = "#9AD0F5"
WIRE_SELECTED_COLOR = "#E8922D"

_CHEVRON_URL = _ui_svg_url("chevron_down")
_CHEVRON_CSS = f'image: url("{_CHEVRON_URL}"); width: 12px; height: 12px;' if _CHEVRON_URL else ""

STUDIO_STYLESHEET = f"""
QMainWindow, QDialog {{
    background-color: {COMFY_BG_COLOR};
    color: {COMFY_TEXT_INPUT};
    font-family: 'Segoe UI', 'Inter', sans-serif;
    font-size: 12px;
}}

QMainWindow::separator {{
    background-color: {COMFY_STROKE};
    width: 1px;
    height: 1px;
}}

QToolTip {{
    background-color: {COMFY_SURFACE_CARD};
    color: {COMFY_TEXT_PRIMARY};
    border: 1px solid {COMFY_BORDER};
    border-radius: 5px;
    padding: 4px 8px;
}}

/* Inline Top Menu Bar (Single Row) */
QMenuBar {{
    background-color: transparent;
    color: {COMFY_TEXT_SECONDARY};
    border: none;
    padding: 0px 2px;
    margin: 0px;
    font-size: 12px;
}}
QMenuBar::item {{
    background: transparent;
    padding: 5px 9px;
    margin: 0px;
    border-radius: 5px;
}}
QMenuBar::item:selected {{
    background-color: {COMFY_SURFACE_CARD};
    color: {COMFY_TEXT_PRIMARY};
}}
QMenu {{
    background-color: #1E1D1B;
    color: {COMFY_TEXT_INPUT};
    border: 1px solid #3D3934;
    border-radius: 8px;
    padding: 5px;
}}
QMenu::item {{
    padding: 6px 28px 6px 10px;
    border-radius: 5px;
    margin: 1px 0px;
}}
QMenu::item:selected {{
    background-color: #2F2B27;
    color: #FFFFFF;
}}
QMenu::item:disabled {{
    color: #635E58;
    background-color: transparent;
}}
QMenu::separator {{
    height: 1px;
    background: #302D29;
    margin: 5px 8px;
}}

/* Workflow Tab & Action Bar (Row 2) */
QWidget#TopHeaderContainer {{
    background-color: {COMFY_MENU_BG};
}}
QWidget#ComfyTopBar {{
    background-color: {COMFY_MENU_BG};
    border-bottom: 1px solid {COMFY_STROKE};
}}
QTabBar#WorkflowTabs {{
    background-color: transparent;
    border: none;
}}
QWidget#WorkflowTabs {{
    background-color: transparent;
    border: none;
}}
QFrame#WorkflowTabItem {{
    background-color: transparent;
    border: none;
    border-bottom: 2px solid transparent;
}}
QFrame#WorkflowTabItem:hover {{
    background-color: #1E1C1A;
}}
QFrame#WorkflowTabItem[selected="true"] {{
    background-color: transparent;
    border-bottom: 2px solid {COMFY_ACCENT_AMBER};
}}
QLabel#WorkflowTabTitle {{
    background-color: transparent;
    color: {COMFY_TEXT_MUTED};
    font-size: 12px;
    font-weight: 500;
}}
QLabel#WorkflowTabTitle[selected="true"] {{
    color: {COMFY_TEXT_PRIMARY};
    font-weight: 600;
}}

QToolButton#NewWorkflowButton {{
    background-color: transparent;
    color: {COMFY_TEXT_MUTED};
    border: none;
    border-radius: 5px;
    padding: 0px;
    margin: 0px 2px;
    font-size: 15px;
    font-weight: 500;
}}
QToolButton#NewWorkflowButton:hover {{
    background-color: {COMFY_SURFACE_CARD};
    color: {COMFY_TEXT_PRIMARY};
}}

/* Flat icon buttons (Undo / Redo) */
QToolButton#ComfyFlatIconBtn {{
    background-color: transparent;
    color: {COMFY_TEXT_SECONDARY};
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 4px 6px;
    min-height: 26px;
}}
QToolButton#ComfyFlatIconBtn:hover {{
    background-color: {COMFY_SURFACE_CARD};
    border-color: {COMFY_STROKE};
    color: {COMFY_TEXT_PRIMARY};
}}
QToolButton#ComfyFlatIconBtn:disabled {{
    color: #4A4641;
}}

/* Pill action buttons (Save / Refresh) */
QToolButton#ComfyIconBtn {{
    background-color: {COMFY_SURFACE_CARD};
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_BORDER};
    border-radius: 6px;
    padding: 4px 11px;
    min-height: 26px;
    font-weight: 500;
}}
QToolButton#ComfyIconBtn:hover {{
    background-color: {COMFY_SURFACE_ELEVATED};
    border-color: #4A453F;
    color: {COMFY_TEXT_PRIMARY};
}}
QToolButton#ComfyIconBtn:disabled {{
    color: #5A554E;
    background-color: {COMFY_MENU_BG};
}}

/* Run / Stop Primary Button */
QPushButton#ComfyRunButton {{
    background-color: #192A20;
    color: #E7F7ED;
    border: 1px solid #2E5B40;
    border-radius: 6px;
    padding: 4px 14px;
    font-weight: 600;
    min-height: 26px;
}}
QPushButton#ComfyRunButton:hover {{
    background-color: #21382A;
    border-color: #3B7652;
}}
QPushButton#ComfyRunButton[running="true"] {{
    background-color: #2C1B1A;
    color: #FCE8E6;
    border: 1px solid #633531;
}}
QPushButton#ComfyRunButton[running="true"]:hover {{
    background-color: #3A2321;
    border-color: #7D423D;
}}

/* Integrated Title Bar Window Controls (Electron / Windows 11 proportions: 46x38) */
QToolButton#WindowCaptionBtn {{
    background-color: transparent;
    border: none;
    border-radius: 0px;
    padding: 0px;
    margin: 0px;
}}
QToolButton#WindowCaptionBtn:hover,
QToolButton#WindowCaptionBtn[hovered="true"] {{
    background-color: rgba(255, 255, 255, 0.08);
}}
QToolButton#WindowCaptionBtn:pressed {{
    background-color: rgba(255, 255, 255, 0.14);
}}
QToolButton#WindowCloseBtn {{
    background-color: transparent;
    border: none;
    border-radius: 0px;
    padding: 0px;
    margin: 0px;
}}
QToolButton#WindowCloseBtn:hover,
QToolButton#WindowCloseBtn[hovered="true"] {{
    background-color: #E81123;
}}
QToolButton#WindowCloseBtn:pressed {{
    background-color: #C42B1C;
}}

/* Floating Bottom-Right Canvas Controls */
QFrame#CanvasFloatingBar {{
    background-color: rgba(23, 22, 21, 235);
    border: 1px solid {COMFY_BORDER};
    border-radius: 7px;
}}
QToolButton#CanvasMenuBtn {{
    background-color: transparent;
    color: {COMFY_TEXT_SECONDARY};
    border: none;
    border-radius: 5px;
    padding: 4px 7px;
    font-size: 11px;
}}
QToolButton#CanvasMenuBtn:hover {{
    background-color: {COMFY_SURFACE_ELEVATED};
    color: {COMFY_TEXT_PRIMARY};
}}

/* Dock Panels */
QDockWidget {{
    titlebar-close-icon: none;
    titlebar-normal-icon: none;
    color: {COMFY_TEXT_PRIMARY};
    font-weight: 600;
}}
QDockWidget::title {{
    background-color: {COMFY_MENU_BG};
    padding: 6px 10px;
    border-bottom: 1px solid {COMFY_STROKE};
}}

QWidget#PanelBody {{
    background-color: {COMFY_MENU_BG};
    border-right: 1px solid {COMFY_STROKE};
}}
QWidget#BottomTerminal {{
    background-color: {COMFY_MENU_BG};
    border-top: 1px solid {COMFY_STROKE};
}}

/* Left Palette Underline Tabs (Nodes | Devices | Apps) */
QTabWidget#PaletteTabs::pane {{
    border: none;
    border-top: 1px solid {COMFY_STROKE};
    background-color: {COMFY_MENU_BG};
}}
QTabWidget#PaletteTabs > QTabBar::tab {{
    background-color: transparent;
    color: {COMFY_TEXT_MUTED};
    padding: 7px 14px;
    margin: 0px;
    border: none;
    border-bottom: 2px solid transparent;
    font-size: 12px;
    font-weight: 500;
}}
QTabWidget#PaletteTabs > QTabBar::tab:hover {{
    color: {COMFY_TEXT_INPUT};
}}
QTabWidget#PaletteTabs > QTabBar::tab:selected {{
    color: {COMFY_TEXT_PRIMARY};
    border-bottom: 2px solid {COMFY_ACCENT_AMBER};
    font-weight: 600;
}}

/* Bottom Terminal Underline Tabs (Meters | Active Connections | Engine & Devices | Logs) */
QTabWidget#BottomTerminalTabs::pane {{
    border: none;
    border-top: 1px solid {COMFY_STROKE};
    background-color: #141312;
}}
QTabWidget#BottomTerminalTabs > QTabBar::tab {{
    background-color: transparent;
    color: {COMFY_TEXT_MUTED};
    padding: 8px 18px;
    margin: 0px;
    border: none;
    border-bottom: 2px solid transparent;
    font-size: 12px;
    font-weight: 500;
}}
QTabWidget#BottomTerminalTabs > QTabBar::tab:hover {{
    color: {COMFY_TEXT_INPUT};
}}
QTabWidget#BottomTerminalTabs > QTabBar::tab:selected {{
    color: {COMFY_TEXT_PRIMARY};
    border-bottom: 2px solid {COMFY_ACCENT_AMBER};
    font-weight: 600;
}}

QTabWidget::pane {{
    border: 1px solid {COMFY_STROKE};
    background-color: {COMFY_SURFACE_PANEL};
}}

QToolButton#TerminalCloseButton {{
    background-color: transparent;
    color: {COMFY_TEXT_MUTED};
    border: none;
    border-radius: 4px;
    font-size: 14px;
    font-weight: 500;
    padding: 2px 6px;
    margin: 1px 4px;
}}
QToolButton#TerminalCloseButton:hover {{
    background-color: #362523;
    color: #F29A94;
}}

/* Bottom Status Strip */
QWidget#BottomToggleStrip {{
    background-color: #151413;
    border-top: 1px solid {COMFY_STROKE};
}}
QStatusBar {{
    background-color: #151413;
    border-top: 1px solid {COMFY_STROKE};
}}
QToolButton#TerminalToggleBtn {{
    background-color: transparent;
    color: {COMFY_TEXT_MUTED};
    border: 1px solid transparent;
    border-radius: 4px;
    padding: 2px 8px;
    font-size: 11px;
    font-weight: 500;
}}
QToolButton#TerminalToggleBtn:hover {{
    background-color: {COMFY_SURFACE_CARD};
    color: {COMFY_TEXT_PRIMARY};
}}
QToolButton#TerminalToggleBtn:checked {{
    color: {COMFY_TEXT_SECONDARY};
}}

/* Sidebar Lists */
QListWidget {{
    background-color: transparent;
    color: {COMFY_TEXT_INPUT};
    border: none;
    outline: none;
    padding: 2px 0px;
}}
QListWidget::item {{
    padding: 6px 8px;
    border-radius: 6px;
    margin: 1px 4px;
}}
QListWidget::item:hover {{
    background-color: #211F1D;
}}
QListWidget::item:selected {{
    background-color: #2A2724;
    color: {COMFY_TEXT_PRIMARY};
}}

/* Clean Borderless Tables in Bottom Terminal */
QTableWidget, QTextEdit, QPlainTextEdit {{
    background-color: #141312;
    color: {COMFY_TEXT_INPUT};
    border: none;
    outline: none;
    gridline-color: transparent;
    selection-background-color: #262320;
    selection-color: {COMFY_TEXT_PRIMARY};
}}
QTableWidget::item {{
    padding: 4px 10px;
    border-bottom: 1px solid #201E1C;
}}
QHeaderView::section {{
    background-color: #141312;
    color: {COMFY_TEXT_SECONDARY};
    padding: 7px 10px;
    border: none;
    border-bottom: 1px solid {COMFY_STROKE};
    font-weight: 600;
    font-size: 11px;
}}

QLineEdit, QComboBox, QSpinBox, QDoubleSpinBox {{
    background-color: {COMFY_INPUT_BG};
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_BORDER};
    border-radius: 5px;
    padding: 4px 8px;
}}
QLineEdit:focus, QComboBox:focus {{
    border-color: {COMFY_ACCENT_AMBER};
}}
QComboBox::drop-down {{
    border: none;
    width: 22px;
}}
QComboBox::down-arrow {{
    {_CHEVRON_CSS}
}}
QComboBox QAbstractItemView {{
    background-color: {COMFY_MENU_BG};
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_BORDER};
    selection-background-color: {COMFY_SURFACE_ELEVATED};
    selection-color: {COMFY_TEXT_PRIMARY};
    max-height: 165px;
}}

QPushButton {{
    background-color: {COMFY_SURFACE_CARD};
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_BORDER};
    border-radius: 5px;
    padding: 5px 10px;
}}
QPushButton:hover {{
    background-color: {COMFY_SURFACE_ELEVATED};
    color: {COMFY_TEXT_PRIMARY};
}}

/* Amber Sliders */
QSlider::horizontal {{
    min-height: 18px;
    background: transparent;
}}
QSlider::groove:horizontal {{
    height: 4px;
    background: #2E2B28;
    border: none;
    border-radius: 2px;
}}
QSlider::handle:horizontal {{
    background-color: #FFFFFF;
    border: 2px solid #FFFFFF;
    width: 10px;
    height: 10px;
    margin: -5px 0px;
    border-radius: 7px;
}}
QSlider::sub-page:horizontal {{
    background-color: {COMFY_ACCENT_AMBER};
    border-radius: 2px;
}}

/* Clean Rounded Checkboxes */
QCheckBox {{
    spacing: 7px;
    color: {COMFY_TEXT_SECONDARY};
}}
QCheckBox::indicator {{
    width: 14px;
    height: 14px;
    border-radius: 3px;
    border: 1px solid #44403B;
    background: #171615;
}}
QCheckBox::indicator:hover {{
    border-color: #6B655E;
}}
QCheckBox::indicator:checked {{
    background: {COMFY_ACCENT_AMBER};
    border-color: {COMFY_ACCENT_AMBER_HOVER};
}}

QProgressBar {{
    background-color: #24211E;
    border: none;
    border-radius: 3px;
    text-align: right;
    color: {COMFY_TEXT_SECONDARY};
    height: 6px;
}}
QProgressBar::chunk {{
    background-color: {COMFY_ACCENT_GREEN};
    border-radius: 3px;
}}

QScrollBar:vertical {{
    background: transparent;
    width: 7px;
    margin: 2px;
}}
QScrollBar::handle:vertical {{
    background: #332F2B;
    border-radius: 3px;
    min-height: 24px;
}}
QScrollBar::handle:vertical:hover {{
    background: #4E4842;
}}
QScrollBar::add-line:vertical, QScrollBar::sub-line:vertical {{
    height: 0px;
}}

/* Inline Widgets hosted inside NodeItem proxy */
QWidget#NodeInlineWidgetRoot {{
    background-color: transparent;
}}
QWidget#NodeInlineWidgetRoot QLabel {{
    color: {COMFY_TEXT_SECONDARY};
    font-size: 11px;
    background-color: transparent;
}}
QWidget#NodeInlineWidgetRoot QComboBox {{
    combobox-popup: 0;
}}
QWidget#NodeInlineWidgetRoot QComboBox QAbstractItemView {{
    background-color: {COMFY_MENU_BG};
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_BORDER};
    selection-background-color: {COMFY_SURFACE_ELEVATED};
    selection-color: {COMFY_TEXT_PRIMARY};
    max-height: 165px;
}}
QWidget#NodeInlineWidgetRoot QComboBox,
QWidget#NodeInlineWidgetRoot QLineEdit {{
    background-color: #161514;
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_WIDGET_OUTLINE};
    border-radius: 5px;
    padding: 3px 8px;
    font-size: 11px;
    min-height: 22px;
}}
QWidget#NodeInlineWidgetRoot QComboBox:hover,
QWidget#NodeInlineWidgetRoot QLineEdit:focus {{
    border-color: #6B655D;
}}
QWidget#NodeInlineWidgetRoot QPushButton {{
    background-color: #2B2825;
    color: {COMFY_TEXT_INPUT};
    border: 1px solid {COMFY_WIDGET_OUTLINE};
    border-radius: 5px;
    padding: 3px 8px;
    font-size: 11px;
    min-height: 22px;
}}
QWidget#NodeInlineWidgetRoot QPushButton:hover {{
    background-color: #36322E;
}}
QWidget#NodeInlineWidgetRoot QCheckBox {{
    color: {COMFY_TEXT_SECONDARY};
    font-size: 11px;
    spacing: 7px;
    background-color: transparent;
}}
"""
