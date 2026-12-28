"""SVG vector icon system for Phonoodle Studio."""

from __future__ import annotations

import sys
from functools import lru_cache
from pathlib import Path
from typing import Callable, Dict, Optional

from PySide6.QtCore import QPointF, QRectF, Qt
from PySide6.QtGui import (
    QBrush,
    QColor,
    QIcon,
    QLinearGradient,
    QPainter,
    QPainterPath,
    QPen,
    QPixmap,
)
from PySide6.QtSvg import QSvgRenderer

from phonoodle.engine_bridge import DataFlow, NodeType
from phonoodle.ui.theme import NODE_ACCENT_COLORS


def _icons_root() -> Path:
    candidates = []
    if getattr(sys, "frozen", False):
        meipass = getattr(sys, "_MEIPASS", None)
        if meipass:
            candidates.append(Path(meipass) / "assets" / "icons")
        candidates.append(Path(sys.executable).resolve().parent / "assets" / "icons")
    candidates.append(Path(__file__).resolve().parent.parent.parent / "assets" / "icons")
    for c in candidates:
        if c.is_dir():
            return c
    return candidates[-1]


def svg_icon_path(rel_path: str) -> str:
    """Return forward-slash absolute path to an icon SVG inside assets/icons/."""
    p = _icons_root() / rel_path
    return str(p).replace("\\", "/")


@lru_cache(maxsize=64)
def _svg_renderer(rel_path: str) -> Optional[QSvgRenderer]:
    p = _icons_root() / rel_path
    if not p.is_file():
        return None
    renderer = QSvgRenderer(str(p))
    if not renderer.isValid():
        return None
    return renderer


def _render_svg_to_painter(p: QPainter, rect: QRectF, rel_path: str) -> bool:
    renderer = _svg_renderer(rel_path)
    if renderer is None:
        return False
    renderer.render(p, rect)
    return True


def _render_icon(draw_fn: Callable[[QPainter, QRectF], None], size: int = 18) -> QIcon:
    icon = QIcon()
    for scale in (1, 2):
        px = int(size * scale)
        pm = QPixmap(px, px)
        pm.fill(Qt.GlobalColor.transparent)
        pm.setDevicePixelRatio(float(scale))
        p = QPainter(pm)
        p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
        draw_fn(p, QRectF(0.0, 0.0, float(size), float(size)))
        p.end()
        icon.addPixmap(pm)
    return icon


def _draw_app_brand(p: QPainter, r: QRectF) -> None:
    if _render_svg_to_painter(p, r, "app_icon.svg"):
        return
    p.save()
    try:
        side = min(r.width(), r.height())
        if side <= 0.0:
            return
        scale = side / 237.0
        cx = r.x() + r.width() * 0.5
        cy = r.y() + r.height() * 0.5
        p.translate(cx, cy)
        p.scale(scale, scale)
        p.translate(-128.0, -128.0)

        g_ring = QLinearGradient(14.0, 200.0, 242.0, 56.0)
        g_ring.setColorAt(0.0, QColor("#FFC400"))
        g_ring.setColorAt(0.5, QColor("#FF7A00"))
        g_ring.setColorAt(1.0, QColor("#E8262D"))
        ring_pen = QPen(QBrush(g_ring), 15.0)
        ring_pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        p.setPen(ring_pen)
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawEllipse(QPointF(128.0, 128.0), 109.5, 109.5)
    finally:
        p.restore()


_NODE_SVG_MAP: Dict[NodeType, str] = {
    NodeType.APP_CAPTURE: "nodes/app_capture.svg",
    NodeType.SYSTEM_CAPTURE: "nodes/system_capture.svg",
    NodeType.MIC_INPUT: "nodes/mic_input.svg",
    NodeType.VIRTUAL_INPUT: "nodes/virtual_input.svg",
    NodeType.AUDIO_PLAYER: "nodes/audio_player.svg",
    NodeType.VOLUME: "nodes/volume.svg",
    NodeType.GAIN: "nodes/gain.svg",
    NodeType.MIXER: "nodes/mixer.svg",
    NodeType.SPLITTER: "nodes/splitter.svg",
    NodeType.MUTE: "nodes/mute.svg",
    NodeType.STEREO_TO_MONO: "nodes/stereo_to_mono.svg",
    NodeType.MONO_TO_STEREO: "nodes/mono_to_stereo.svg",
    NodeType.CHANNEL_MAP: "nodes/channel_map.svg",
    NodeType.EQUALIZER: "nodes/equalizer.svg",
    NodeType.SPEAKER_OUTPUT: "nodes/speaker_output.svg",
    NodeType.VIRTUAL_OUTPUT: "nodes/virtual_output.svg",
    NodeType.FILE_RECORDING: "nodes/file_recording.svg",
}


_UI_SVG_MAP: Dict[str, str] = {
    "app_brand": "app_icon.svg",
    "new_workflow": "ui/new_workflow.svg",
    "open_file": "ui/folder.svg",
    "save_file": "ui/save_file.svg",
    "save_as": "ui/save_as.svg",
    "undo": "ui/undo.svg",
    "redo": "ui/redo.svg",
    "refresh": "ui/refresh.svg",
    "play": "ui/play_btn.svg",
    "stop": "ui/stop_btn.svg",
    "play_btn": "ui/play_btn.svg",
    "stop_btn": "ui/stop_btn.svg",
    "player_play": "ui/player_play.svg",
    "player_pause": "ui/player_pause.svg",
    "player_stop": "ui/player_stop.svg",
    "folder": "ui/folder.svg",
    "chevron_down": "ui/chevron_down.svg",
    "select_all": "ui/select_all.svg",
    "group": "ui/group.svg",
    "delete": "ui/delete.svg",
    "zoom_in": "ui/zoom_in.svg",
    "zoom_out": "ui/zoom_out.svg",
    "zoom_fit": "ui/zoom_fit.svg",
    "terminal": "ui/terminal.svg",
    "palette": "ui/palette.svg",
    "win_minimize": "ui/win_minimize.svg",
    "win_maximize": "ui/win_maximize.svg",
    "win_restore": "ui/win_restore.svg",
    "win_close": "ui/win_close.svg",
    "win_close_hover": "ui/win_close_hover.svg",
}


@lru_cache(maxsize=32)
def _node_svg_pixmap(node_type: NodeType, px_size: int = 48) -> Optional[QPixmap]:
    """Pre-render a node SVG icon into a cached HiDPI QPixmap for fast canvas painting."""
    rel = _NODE_SVG_MAP.get(node_type)
    if not rel:
        return None
    renderer = _svg_renderer(rel)
    if renderer is None:
        return None
    pm = QPixmap(px_size, px_size)
    pm.fill(Qt.GlobalColor.transparent)
    p = QPainter(pm)
    p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
    renderer.render(p, QRectF(0.0, 0.0, float(px_size), float(px_size)))
    p.end()
    return pm


def draw_node_type_icon(p: QPainter, rect: QRectF, node_type: NodeType) -> None:
    """Render the cached SVG pixmap icon for ``node_type`` inside ``rect``."""
    pm = _node_svg_pixmap(node_type, 48)
    if pm is not None:
        p.save()
        p.setRenderHint(QPainter.RenderHint.SmoothPixmapTransform, True)
        p.drawPixmap(rect, pm, QRectF(0.0, 0.0, float(pm.width()), float(pm.height())))
        p.restore()
        return

    # Minimal geometric fallback if an SVG file is missing
    p.save()
    p.setRenderHint(QPainter.RenderHint.Antialiasing, True)
    accent = NODE_ACCENT_COLORS.get(node_type, "#E8922D")
    p.setPen(Qt.PenStyle.NoPen)
    p.setBrush(QColor(accent))
    p.drawEllipse(rect.adjusted(3, 3, -3, -3))
    p.restore()


@lru_cache(maxsize=96)
def ui_icon(name: str, size: int = 18) -> QIcon:
    """Return a cached HiDPI QIcon rendered from SVG for a named UI action."""
    if name == "app_brand":
        return _render_icon(_draw_app_brand, size)
    rel = _UI_SVG_MAP.get(name)
    if rel is not None:
        return _render_icon(lambda p, r, path=rel: _render_svg_to_painter(p, r, path), size)
    return QIcon()


@lru_cache(maxsize=64)
def workflow_tab_icon(color_hex: str, size: int = 12, running: bool = False) -> QIcon:
    """Return a minimal sleek status indicator icon for workflow tabs."""
    def _draw(p: QPainter, r: QRectF) -> None:
        cx = r.x() + r.width() * 0.5
        cy = r.y() + r.height() * 0.5
        if running:
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(88, 185, 141, 60))
            p.drawEllipse(QPointF(cx, cy), r.width() * 0.42, r.height() * 0.42)
            p.setBrush(QColor("#58B98D"))
            p.drawEllipse(QPointF(cx, cy), r.width() * 0.24, r.height() * 0.24)
        else:
            p.setPen(Qt.PenStyle.NoPen)
            p.setBrush(QColor(color_hex))
            p.setOpacity(0.55)
            p.drawEllipse(QPointF(cx, cy), r.width() * 0.20, r.height() * 0.20)

    return _render_icon(_draw, size)


@lru_cache(maxsize=32)
def node_type_icon(node_type: NodeType, size: int = 18) -> QIcon:
    """Return a cached HiDPI SVG QIcon for ``node_type``."""
    return _render_icon(lambda p, r: draw_node_type_icon(p, r, node_type), size)


@lru_cache(maxsize=16)
def device_icon(is_capture: bool, is_virtual: bool, size: int = 18) -> QIcon:
    """Return a device item SVG icon matching capture/render and physical/virtual."""
    if is_capture:
        nt = NodeType.VIRTUAL_INPUT if is_virtual else NodeType.MIC_INPUT
    else:
        nt = NodeType.VIRTUAL_OUTPUT if is_virtual else NodeType.SPEAKER_OUTPUT
    return node_type_icon(nt, size)


@lru_cache(maxsize=8)
def app_session_icon(has_audio: bool, size: int = 18) -> QIcon:
    """Return an SVG-styled icon for running app items in the Apps palette."""
    if has_audio:
        return node_type_icon(NodeType.APP_CAPTURE, size)

    def _draw(p: QPainter, r: QRectF) -> None:
        w, h = r.width(), r.height()
        pen = QPen(QColor("#6E6861"), max(1.3, w * 0.08))
        pen.setCapStyle(Qt.PenCapStyle.RoundCap)
        pen.setJoinStyle(Qt.PenJoinStyle.RoundJoin)
        p.setPen(pen)
        p.setBrush(Qt.BrushStyle.NoBrush)
        p.drawRoundedRect(QRectF(w * 0.14, h * 0.18, w * 0.72, h * 0.64), 2.5, 2.5)
        p.drawLine(QPointF(w * 0.14, h * 0.36), QPointF(w * 0.86, h * 0.36))

    return _render_icon(_draw, size)
