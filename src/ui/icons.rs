use egui::{Image, ImageSource, Vec2};
use crate::core::NodeType;

pub const APP_ICON_SVG: ImageSource<'static> = egui::include_image!("../../assets/icons/app_icon.svg");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiIcon {
    ActivityApps,
    ActivityDevices,
    ActivityNodes,
    ActivityTemplates,
    ActivityWorkflows,
    CanvasEmptyNodes,
    CenterOrigin,
    ChevronDown,
    ChevronUp,
    CloseTab,
    Delete,
    FilterFunnel,
    Folder,
    MinimapGrid,
    NewWorkflow,
    PanHand,
    PlayerPause,
    PlayerPlay,
    PlayBtn,
    PlayMono,
    Redo,
    Refresh,
    SaveAs,
    SaveFile,
    Search,
    SelectAll,
    SelectPointer,
    StopBtn,
    Terminal,
    Undo,
    WinClose,
    WinCloseHover,
    WinMaximize,
    WinMinimize,
    WinRestore,
    ZoomFit,
    ZoomIn,
    ZoomOut,
}

#[must_use]
pub const fn ui_icon_source(icon: UiIcon) -> ImageSource<'static> {
    match icon {
        UiIcon::ActivityApps => egui::include_image!("../../assets/icons/ui/activity_apps.svg"),
        UiIcon::ActivityDevices => egui::include_image!("../../assets/icons/ui/activity_devices.svg"),
        UiIcon::ActivityNodes => egui::include_image!("../../assets/icons/ui/activity_nodes.svg"),
        UiIcon::ActivityTemplates => {
            egui::include_image!("../../assets/icons/ui/activity_templates.svg")
        }
        UiIcon::ActivityWorkflows => {
            egui::include_image!("../../assets/icons/ui/activity_workflows.svg")
        }
        UiIcon::CanvasEmptyNodes => {
            egui::include_image!("../../assets/icons/ui/canvas_empty_nodes.svg")
        }
        UiIcon::CenterOrigin => egui::include_image!("../../assets/icons/ui/center_origin.svg"),
        UiIcon::ChevronDown => egui::include_image!("../../assets/icons/ui/chevron_down.svg"),
        UiIcon::ChevronUp => egui::include_image!("../../assets/icons/ui/chevron_up.svg"),
        UiIcon::CloseTab => egui::include_image!("../../assets/icons/ui/close_tab.svg"),
        UiIcon::Delete => egui::include_image!("../../assets/icons/ui/delete.svg"),
        UiIcon::FilterFunnel => egui::include_image!("../../assets/icons/ui/filter_funnel.svg"),
        UiIcon::Folder => egui::include_image!("../../assets/icons/ui/folder.svg"),
        UiIcon::MinimapGrid => egui::include_image!("../../assets/icons/ui/minimap_grid.svg"),
        UiIcon::NewWorkflow => egui::include_image!("../../assets/icons/ui/new_workflow.svg"),
        UiIcon::PanHand => egui::include_image!("../../assets/icons/ui/pan_hand.svg"),
        UiIcon::PlayerPause => egui::include_image!("../../assets/icons/ui/player_pause.svg"),
        UiIcon::PlayerPlay => egui::include_image!("../../assets/icons/ui/player_play.svg"),
        UiIcon::PlayBtn => egui::include_image!("../../assets/icons/ui/play_btn.svg"),
        UiIcon::PlayMono => egui::include_image!("../../assets/icons/ui/play_mono.svg"),
        UiIcon::Redo => egui::include_image!("../../assets/icons/ui/redo.svg"),
        UiIcon::Refresh => egui::include_image!("../../assets/icons/ui/refresh.svg"),
        UiIcon::SaveAs => egui::include_image!("../../assets/icons/ui/save_as.svg"),
        UiIcon::SaveFile => egui::include_image!("../../assets/icons/ui/save_file.svg"),
        UiIcon::Search => egui::include_image!("../../assets/icons/ui/search.svg"),
        UiIcon::SelectAll => egui::include_image!("../../assets/icons/ui/select_all.svg"),
        UiIcon::SelectPointer => egui::include_image!("../../assets/icons/ui/select_pointer.svg"),
        UiIcon::StopBtn => egui::include_image!("../../assets/icons/ui/stop_btn.svg"),
        UiIcon::Terminal => egui::include_image!("../../assets/icons/ui/terminal.svg"),
        UiIcon::Undo => egui::include_image!("../../assets/icons/ui/undo.svg"),
        UiIcon::WinClose => egui::include_image!("../../assets/icons/ui/win_close.svg"),
        UiIcon::WinCloseHover => egui::include_image!("../../assets/icons/ui/win_close_hover.svg"),
        UiIcon::WinMaximize => egui::include_image!("../../assets/icons/ui/win_maximize.svg"),
        UiIcon::WinMinimize => egui::include_image!("../../assets/icons/ui/win_minimize.svg"),
        UiIcon::WinRestore => egui::include_image!("../../assets/icons/ui/win_restore.svg"),
        UiIcon::ZoomFit => egui::include_image!("../../assets/icons/ui/zoom_fit.svg"),
        UiIcon::ZoomIn => egui::include_image!("../../assets/icons/ui/zoom_in.svg"),
        UiIcon::ZoomOut => egui::include_image!("../../assets/icons/ui/zoom_out.svg"),
    }
}

#[must_use]
pub const fn node_icon_source(node_type: NodeType) -> ImageSource<'static> {
    match node_type {
        NodeType::AppCapture => egui::include_image!("../../assets/icons/nodes/app_capture.svg"),
        NodeType::SystemCapture => egui::include_image!("../../assets/icons/nodes/system_capture.svg"),
        NodeType::MicInput => egui::include_image!("../../assets/icons/nodes/mic_input.svg"),
        NodeType::VirtualInput => egui::include_image!("../../assets/icons/nodes/virtual_input.svg"),
        NodeType::AudioPlayer => egui::include_image!("../../assets/icons/nodes/audio_player.svg"),
        NodeType::Volume => egui::include_image!("../../assets/icons/nodes/volume.svg"),
        NodeType::Gain => egui::include_image!("../../assets/icons/nodes/gain.svg"),
        NodeType::Mixer => egui::include_image!("../../assets/icons/nodes/mixer.svg"),
        NodeType::Splitter => egui::include_image!("../../assets/icons/nodes/splitter.svg"),
        NodeType::Mute => egui::include_image!("../../assets/icons/nodes/mute.svg"),
        NodeType::StereoToMono => egui::include_image!("../../assets/icons/nodes/stereo_to_mono.svg"),
        NodeType::MonoToStereo => egui::include_image!("../../assets/icons/nodes/mono_to_stereo.svg"),
        NodeType::ChannelMap => egui::include_image!("../../assets/icons/nodes/channel_map.svg"),
        NodeType::Equalizer => egui::include_image!("../../assets/icons/nodes/equalizer.svg"),
        NodeType::SpeakerOutput => egui::include_image!("../../assets/icons/nodes/speaker_output.svg"),
        NodeType::VirtualOutput => egui::include_image!("../../assets/icons/nodes/virtual_output.svg"),
        NodeType::FileRecording => egui::include_image!("../../assets/icons/nodes/file_recording.svg"),
    }
}

pub fn ui_icon_image(icon: UiIcon, size: f32) -> Image<'static> {
    Image::new(ui_icon_source(icon)).fit_to_exact_size(Vec2::splat(size))
}

pub fn node_icon_image(node_type: NodeType, size: f32) -> Image<'static> {
    Image::new(node_icon_source(node_type)).fit_to_exact_size(Vec2::splat(size))
}
