use crate::{
    config::Config,
    downloader::VideoQuality,
    encoder::EncodingPreset,
    progress::{ProgressInfo, ProgressReporter},
    YtDler,
};
use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use log::{debug, error};
use tokio;

/// GUI Application State
/// 
/// Expected to be used by: Main GUI thread, progress updates
/// Last Change Made: GUI application state management structure
#[derive(Debug)]
pub struct YtDlerGui {
    // Input fields
    url: String,
    output_dir: String,
    
    // Configuration
    config: Config,
    selected_quality: String,
    selected_preset: EncodingPreset,
    download_only: bool,
    
    // Operation state
    operation_state: OperationState,
    progress: Arc<Mutex<Option<ProgressInfo>>>,
    download_progress: Arc<Mutex<Option<ProgressInfo>>>,
    encoding_progress: Arc<Mutex<Option<ProgressInfo>>>,
    status_message: String,
    error_message: Option<String>,
    
    // Internal state
    last_progress_update: Instant,
    show_advanced: bool,
    show_about: bool,
}

/// Current operation state
/// 
/// Expected to be used by: GUI state management, button enabling/disabling
/// Last Change Made: Operation state tracking for UI updates
#[derive(Debug, Clone, PartialEq)]
enum OperationState {
    Idle,
    Downloading,
    Encoding,
    Complete,
    Error,
    Cancelled,
}

/// Progress reporter for GUI
/// 
/// Expected to be used by: Background operations, progress updates
/// Last Change Made: GUI-specific progress reporter implementation
#[derive(Clone)]
struct GuiProgressReporter {
    progress: Arc<Mutex<Option<ProgressInfo>>>,
}

impl GuiProgressReporter {
    fn new(progress: Arc<Mutex<Option<ProgressInfo>>>) -> Self {
        Self { progress }
    }
}

impl ProgressReporter for GuiProgressReporter {
    fn update(&mut self, info: &ProgressInfo) {
        // Update with better thread-safety and guaranteed mutex release
        match self.progress.lock() {
            Ok(mut guard) => {
                *guard = Some(info.clone());
                // The guard is automatically dropped here when it goes out of scope
            }
            Err(e) => {
                // Log poisoned mutex error but don't panic
                error!("Failed to update progress: {}", e);
            }
        }
    }

    fn complete(&mut self, message: String) {
        if let Ok(mut progress) = self.progress.lock() {
            if let Some(ref mut info) = *progress {
                info.message = message;
                info.progress = 1.0;
            } else {
                *progress = Some(ProgressInfo {
                    progress: 1.0,
                    stage: "Complete".to_string(),
                    message,
                    bytes_processed: 0,
                    total_bytes: Some(0),
                    speed_bps: None,
                    eta: None,
                    start_time: Instant::now(),
                    cancellable: false,
                });
            }
        }
    }

    fn error(&mut self, error: String) {
        if let Ok(mut progress) = self.progress.lock() {
            if let Some(ref mut info) = *progress {
                info.message = format!("Error: {}", error);
                info.stage = "Error".to_string();
            } else {
                *progress = Some(ProgressInfo {
                    progress: 0.0,
                    stage: "Error".to_string(),
                    message: format!("Error: {}", error),
                    bytes_processed: 0,
                    total_bytes: Some(0),
                    speed_bps: None,
                    eta: None,
                    start_time: Instant::now(),
                    cancellable: false,
                });
            }
        }
    }

    fn is_cancelled(&self) -> bool {
        if let Ok(progress) = self.progress.lock() {
            if let Some(ref _info) = *progress {
                // Check if user wants to cancel based on some condition
                // For now, we'll implement cancellation through the GUI state
                return false;
            }
        }
        false
    }

    fn clone_box(&self) -> Box<dyn ProgressReporter> {
        Box::new(self.clone())
    }
}

impl Default for YtDlerGui {
    fn default() -> Self {
        let config = Config::load().unwrap_or_default();
        let output_dir = config.output.output_directory.to_string_lossy().to_string();
        
        Self {
            url: String::new(),
            output_dir,
            config,
            selected_quality: "best".to_string(),
            selected_preset: EncodingPreset::Mp4Adaptive,
            download_only: false,
            operation_state: OperationState::Idle,
            progress: Arc::new(Mutex::new(None)),
            download_progress: Arc::new(Mutex::new(None)),
            encoding_progress: Arc::new(Mutex::new(None)),
            status_message: "Ready".to_string(),
            error_message: None,
            last_progress_update: Instant::now(),
            show_advanced: false,
            show_about: false,
        }
    }
}

impl YtDlerGui {
    /// Create new GUI application
    /// 
    /// Expected to be called by: Main function, eframe setup
    /// Last Change Made: GUI application initialization
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self::default()
    }

    /// Start download operation
    /// 
    /// Expected to be called by: Download button click
    /// Last Change Made: Asynchronous download operation with progress reporting
    fn start_download(&mut self) {
        if self.url.is_empty() {
            self.error_message = Some("Please enter a YouTube URL".to_string());
            return;
        }

        self.operation_state = OperationState::Downloading;
        self.status_message = "Starting download...".to_string();
        self.error_message = None;
        
        // Reset progress
        if let Ok(mut progress) = self.progress.lock() {
            *progress = None;
        }
        if let Ok(mut download_progress) = self.download_progress.lock() {
            *download_progress = None;
        }
        if let Ok(mut encoding_progress) = self.encoding_progress.lock() {
            *encoding_progress = None;
        }

        // Create progress reporter
        let url = self.url.clone();
        let output_dir = PathBuf::from(&self.output_dir);
        let download_only = self.download_only;
        let preset = self.selected_preset.clone();
        let selected_quality = self.selected_quality.clone();
        let progress_clone = self.progress.clone();
        let download_progress_clone = self.download_progress.clone();
        let encoding_progress_clone = self.encoding_progress.clone();

        tokio::spawn(async move {
            let yt_dler = YtDler::new().await.unwrap();
            
            let result = if download_only {
                let progress_reporter = GuiProgressReporter::new(download_progress_clone.clone());
                if selected_quality == "1080p" {
                    yt_dler.download_video(&url, &output_dir, Some(VideoQuality::Height(1080)), Some(Box::new(progress_reporter))).await
                } else {
                    yt_dler.download_video(&url, &output_dir, None, Some(Box::new(progress_reporter))).await
                }
            } else {
                let download_progress_reporter = GuiProgressReporter::new(download_progress_clone.clone());
                let encoding_progress_reporter = GuiProgressReporter::new(encoding_progress_clone.clone());
                yt_dler.download_and_encode(&url, &output_dir, Some(VideoQuality::Height(1080)), Some(preset), Some(Box::new(download_progress_reporter)), Some(Box::new(encoding_progress_reporter))).await
            };

            // Update final state based on result
            if let Ok(mut progress) = progress_clone.lock() {
                match result {
                    Ok(path) => {
                        *progress = Some(ProgressInfo {
                            progress: 1.0,
                            stage: "Complete".to_string(),
                            message: format!("Completed: {}", path.display()),
                            bytes_processed: 0,
                            total_bytes: Some(0),
                            speed_bps: None,
                            eta: None,
                            start_time: Instant::now(),
                            cancellable: false,
                        });
                    }
                    Err(e) => {
                        *progress = Some(ProgressInfo {
                            progress: 0.0,
                            stage: "Error".to_string(),
                            message: format!("Error: {}", e),
                            bytes_processed: 0,
                            total_bytes: Some(0),
                            speed_bps: None,
                            eta: None,
                            start_time: Instant::now(),
                            cancellable: false,
                        });
                    }
                }
            }
        });
    }

    /// Cancel current operation
    /// 
    /// Expected to be called by: Cancel button click
    /// Last Change Made: Operation cancellation handling
    fn cancel_operation(&mut self) {
        if let Ok(mut progress) = self.progress.lock() {
            if let Some(ref mut info) = *progress {
                info.cancellable = true;
            }
        }
        self.operation_state = OperationState::Cancelled;
        self.status_message = "Cancelled".to_string();
    }

    /// Update operation state from progress
    /// 
    /// Expected to be called by: GUI update loop
    /// Last Change Made: Progress monitoring and state updates with debug logging
    fn update_from_progress(&mut self) {
        if let Ok(progress) = self.progress.lock() {
            if let Some(ref info) = *progress {
                // Update last_progress_update timestamp to track progress updates
                self.last_progress_update = Instant::now();
                
                debug!("Progress update: {:.1}%, bytes: {}/{}, stage: {}", 
                      info.progress * 100.0,
                      info.bytes_processed,
                      info.total_bytes.map_or(String::from("unknown"), |b| b.to_string()),
                      info.stage);
                  
                if info.progress == 1.0 {
                    if info.message.starts_with("Error:") {
                        self.operation_state = OperationState::Error;
                        self.error_message = Some(info.message.clone());
                    } else {
                        self.operation_state = OperationState::Complete;
                        self.status_message = info.message.clone();
                    }
                } else if info.cancellable {
                    self.operation_state = OperationState::Cancelled;
                } else {
                    // Determine operation type from message
                    if info.message.contains("Downloading") {
                        self.operation_state = OperationState::Downloading;
                    } else if info.message.contains("Encoding") {
                        self.operation_state = OperationState::Encoding;
                    }
                    self.status_message = info.message.clone();
                }
            }
        }
    }

    /// Reset to idle state
    /// 
    /// Expected to be called by: Reset button, new operation start
    /// Last Change Made: State reset for new operations
    fn reset_state(&mut self) {
        self.operation_state = OperationState::Idle;
        self.status_message = "Ready".to_string();
        self.error_message = None;
        if let Ok(mut progress) = self.progress.lock() {
            *progress = None;
        }
        if let Ok(mut download_progress) = self.download_progress.lock() {
            *download_progress = None;
        }
        if let Ok(mut encoding_progress) = self.encoding_progress.lock() {
            *encoding_progress = None;
        }
    }

    /// Calculate responsive scaling factors based on window size
    /// 
    /// Expected to be called by: render_main_ui
    /// Last Change Made: Added responsive design calculations for text and element scaling
    fn calculate_responsive_scale(&self, available_rect: egui::Rect) -> (f32, f32, f32) {
        let width = available_rect.width();
        let height = available_rect.height();
        
        // Base dimensions (optimal size)
        let base_width = 800.0;
        let base_height = 600.0;
        
        // Calculate scale factors (clamp to reasonable ranges)
        let width_scale = (width / base_width).clamp(0.6, 1.5);
        let height_scale = (height / base_height).clamp(0.6, 1.5);
        
        // Use the smaller scale to maintain proportions
        let ui_scale = width_scale.min(height_scale);
        
        // Separate text scale that's less aggressive
        let text_scale = (width_scale * 0.7 + height_scale * 0.3).clamp(0.75, 1.2);
        
        (ui_scale, text_scale, width_scale)
    }

    /// Render main UI with synth wave aesthetic and responsive scaling
    /// 
    /// Expected to be called by: eframe update loop
    /// Last Change Made: Added responsive scaling for all UI elements and text
    fn render_main_ui(&mut self, ctx: &egui::Context) {
        // Calculate responsive scaling
        let available_rect = ctx.screen_rect();
        let (ui_scale, text_scale, width_scale) = self.calculate_responsive_scale(available_rect);
        
        // Set synth wave theme with neon colors
        let mut style = (*ctx.style()).clone();
        
        // Synth wave color palette
        let neon_pink = egui::Color32::from_rgb(255, 20, 147);  // Deep pink
        let neon_cyan = egui::Color32::from_rgb(0, 255, 255);   // Cyan
        let neon_purple = egui::Color32::from_rgb(138, 43, 226); // Blue violet
        let neon_green = egui::Color32::from_rgb(57, 255, 20);   // Neon green
        let dark_bg = egui::Color32::from_rgb(10, 10, 25);       // Very dark blue
        let card_bg = egui::Color32::from_rgb(20, 20, 40);       // Dark purple-blue
        let darker_card = egui::Color32::from_rgb(15, 15, 30);   // Even darker
        
        // Scale UI elements
        style.spacing.button_padding = egui::vec2(16.0 * ui_scale, 10.0 * ui_scale);
        style.spacing.item_spacing = egui::vec2(10.0 * ui_scale, 8.0 * ui_scale);
        style.spacing.indent = 24.0 * ui_scale;
        style.visuals.window_rounding = egui::Rounding::same(15.0 * ui_scale);
        style.visuals.panel_fill = dark_bg;
        
        // Widget styling with neon accents
        style.visuals.widgets.noninteractive.bg_fill = card_bg;
        style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(8.0 * ui_scale);
        style.visuals.widgets.inactive.bg_fill = card_bg;
        style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0 * ui_scale, neon_cyan);
        style.visuals.widgets.inactive.rounding = egui::Rounding::same(8.0 * ui_scale);
        style.visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(40, 40, 80);
        style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(2.0 * ui_scale, neon_pink);
        style.visuals.widgets.hovered.rounding = egui::Rounding::same(8.0 * ui_scale);
        style.visuals.widgets.active.bg_fill = egui::Color32::from_rgb(60, 20, 80);
        style.visuals.widgets.active.bg_stroke = egui::Stroke::new(2.0 * ui_scale, neon_purple);
        style.visuals.widgets.active.rounding = egui::Rounding::same(8.0 * ui_scale);
        
        // Text colors
        style.visuals.override_text_color = Some(neon_cyan);
        style.visuals.hyperlink_color = neon_pink;
        style.visuals.warn_fg_color = neon_green;
        style.visuals.error_fg_color = neon_pink;
        
        ctx.set_style(style);

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(dark_bg))
            .show(ctx, |ui| {
            // Calculate responsive layout
            let available_width = ui.available_width();
            let content_width = (available_width * 0.85 * width_scale).min(700.0 * ui_scale).max(450.0 * ui_scale);
            let left_margin = (available_width - content_width) / 2.0;
            
            ui.allocate_ui_with_layout(
                egui::vec2(available_width, ui.available_height()),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.add_space(25.0 * ui_scale);
                    
                    // Center content column
                    ui.allocate_ui_with_layout(
                        egui::vec2(content_width, ui.available_height()),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(left_margin);
                                ui.vertical(|ui| {
                                    // Synth wave header with neon styling
                                    egui::Frame::none()
                                        .fill(darker_card)
                                        .stroke(egui::Stroke::new(2.0 * ui_scale, neon_pink))
                                        .rounding(egui::Rounding::same(20.0 * ui_scale))
                                        .inner_margin(egui::Margin::same(25.0 * ui_scale))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                ui.add_space(15.0 * ui_scale);
                                                ui.label(egui::RichText::new("▶")
                                                    .size(40.0 * text_scale)
                                                    .color(neon_pink));
                                                ui.add_space(15.0 * ui_scale);
                                                ui.vertical(|ui| {
                                                    ui.label(egui::RichText::new("Y T - D L E R")
                                                        .size(32.0 * text_scale)
                                                        .color(neon_cyan)
                                                        .monospace());
                                                    ui.label(egui::RichText::new("◉ NEURAL DOWNLOAD INTERFACE ◉")
                                                        .size(14.0 * text_scale)
                                                        .color(neon_purple)
                                                        .monospace());
                                                });
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(egui::RichText::new("▓▒░")
                                                        .size(28.0 * text_scale)
                                                        .color(neon_green));
                                                });
                                            });
                                        });
                                    
                                    ui.add_space(30.0 * ui_scale);
                                    
                                    // Main input card with synth wave styling
                                    egui::Frame::none()
                                        .fill(card_bg)
                                        .stroke(egui::Stroke::new(2.0 * ui_scale, neon_cyan))
                                        .rounding(egui::Rounding::same(15.0 * ui_scale))
                                        .inner_margin(egui::Margin::same(25.0 * ui_scale))
                                        .show(ui, |ui| {
                                            // URL input with neon styling
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("◆")
                                                    .size(16.0 * text_scale)
                                                    .color(neon_pink));
                                                ui.label(egui::RichText::new("NEURAL LINK")
                                                    .size(16.0 * text_scale)
                                                    .color(neon_cyan)
                                                    .monospace());
                                            });
                                            let _url_response = ui.add_sized(
                                                [ui.available_width(), 40.0 * ui_scale],
                                                egui::TextEdit::singleline(&mut self.url)
                                                    .hint_text("https://www.youtube.com/watch?v=...")
                                                    .font(egui::TextStyle::Monospace)
                                            );
                                            
                                            ui.add_space(20.0 * ui_scale);
                                            
                                            // Output directory with synth styling
                                            ui.horizontal(|ui| {
                                                ui.label(egui::RichText::new("◈")
                                                    .size(16.0 * text_scale)
                                                    .color(neon_green));
                                                ui.label(egui::RichText::new("DATA MATRIX")
                                                    .size(16.0 * text_scale)
                                                    .color(neon_cyan)
                                                    .monospace());
                                            });
                                            ui.horizontal(|ui| {
                                                ui.add_sized(
                                                    [ui.available_width() - 90.0 * ui_scale, 40.0 * ui_scale],
                                                    egui::TextEdit::singleline(&mut self.output_dir)
                                                        .hint_text("Select destination matrix...")
                                                        .font(egui::TextStyle::Monospace)
                                                );
                                                if ui.add_sized([80.0 * ui_scale, 40.0 * ui_scale], 
                                                    egui::Button::new(egui::RichText::new("SCAN")
                                                        .color(neon_pink)
                                                        .monospace())
                                                        .fill(darker_card)
                                                        .stroke(egui::Stroke::new(1.5 * ui_scale, neon_pink))
                                                ).clicked() {
                                                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                                        self.output_dir = path.display().to_string();
                                                    }
                                                }
                                            });
                                            
                                            ui.add_space(20.0 * ui_scale);
                                            
                                            // Quality and preset with synth styling
                                            ui.horizontal(|ui| {
                                                ui.vertical(|ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(egui::RichText::new("◇")
                                                            .size(16.0 * text_scale)
                                                            .color(neon_purple));
                                                        ui.label(egui::RichText::new("QUALITY")
                                                            .size(14.0 * text_scale)
                                                            .color(neon_cyan)
                                                            .monospace());
                                                    });
                                                    egui::ComboBox::from_id_source("quality")
                                                        .width(160.0 * ui_scale)
                                                        .selected_text(egui::RichText::new(&self.selected_quality).monospace())
                                                        .show_ui(ui, |ui| {
                                                            ui.selectable_value(&mut self.selected_quality, "best".to_string(), 
                                                                egui::RichText::new("█ MAXIMUM").color(neon_pink).monospace());
                                                            ui.selectable_value(&mut self.selected_quality, "1080p".to_string(), 
                                                                egui::RichText::new("▓ HIGH-DEF").color(neon_cyan).monospace());
                                                            ui.selectable_value(&mut self.selected_quality, "720p".to_string(), 
                                                                egui::RichText::new("▒ STANDARD").color(neon_green).monospace());
                                                            ui.selectable_value(&mut self.selected_quality, "worst".to_string(), 
                                                                egui::RichText::new("░ MINIMAL").color(neon_purple).monospace());
                                                        });
                                                });
                                                
                                                ui.add_space(25.0 * ui_scale);
                                                
                                                ui.vertical(|ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.label(egui::RichText::new("◈")
                                                            .size(16.0 * text_scale)
                                                            .color(neon_green));
                                                        ui.label(egui::RichText::new("CODEC")
                                                            .size(14.0 * text_scale)
                                                            .color(neon_cyan)
                                                            .monospace());
                                                    });
                                                    egui::ComboBox::from_id_source("preset")
                                                        .width(160.0 * ui_scale)
                                                        .selected_text(egui::RichText::new(YtDlerGui::format_preset_display(&self.selected_preset)).monospace())
                                                        .show_ui(ui, |ui| {
                                                            for preset in EncodingPreset::all_presets() {
                                                                ui.selectable_value(&mut self.selected_preset, preset.clone(), 
                                                                    egui::RichText::new(YtDlerGui::format_preset_display(&preset)).color(neon_cyan).monospace());
                                                            }
                                                        });
                                                });
                                            });
                                            
                                            ui.add_space(20.0 * ui_scale);
                                            
                                            // Download only checkbox with synth styling
                                            ui.horizontal(|ui| {
                                                ui.checkbox(&mut self.download_only, "");
                                                ui.label(egui::RichText::new("◦ DOWNLOAD ONLY MODE")
                                                    .size(14.0 * text_scale)
                                                    .color(if self.download_only { neon_pink } else { neon_cyan })
                                                    .monospace());
                                            });
                                        });
                                    
                                    ui.add_space(25.0 * ui_scale);
                                    
                                    // Progress section (only show when active)
                                    if self.operation_state != OperationState::Idle {
                                        self.render_progress_section(ui, ui_scale, text_scale);
                                        ui.add_space(20.0 * ui_scale);
                                    }
                                    
                                    // Error display with better styling
                                    if let Some(ref error) = self.error_message {
                                        egui::Frame::none()
                                            .fill(egui::Color32::from_rgb(80, 30, 30))
                                            .rounding(egui::Rounding::same(8.0 * ui_scale))
                                            .inner_margin(egui::Margin::same(15.0 * ui_scale))
                                            .show(ui, |ui| {
                                                ui.horizontal(|ui| {
                                                    ui.label(egui::RichText::new("❌").size(16.0 * text_scale));
                                                    ui.label(egui::RichText::new(error)
                                                        .color(egui::Color32::LIGHT_RED));
                                                });
                                            });
                                        ui.add_space(15.0 * ui_scale);
                                    }
                                    
                                    // Action buttons with modern styling
                                    self.render_action_buttons(ui, ui_scale, text_scale);
                                    
                                    ui.add_space(30.0 * ui_scale);
                                    
                                    // Footer with synth wave styling
                                    ui.add_space(10.0 * ui_scale);
                                    egui::Frame::none()
                                        .fill(egui::Color32::from_rgb(10, 10, 25))
                                        .stroke(egui::Stroke::new(1.0 * ui_scale, neon_purple))
                                        .rounding(egui::Rounding::same(8.0 * ui_scale))
                                        .inner_margin(egui::Margin::same(15.0 * ui_scale))
                                        .show(ui, |ui| {
                                            ui.horizontal(|ui| {
                                                // Advanced settings button
                                                if ui.add_sized(
                                                    [140.0 * ui_scale, 30.0 * ui_scale],
                                                    egui::Button::new(
                                                        egui::RichText::new("⚙ ADVANCED")
                                                            .size(12.0 * text_scale)
                                                            .color(neon_cyan)
                                                            .monospace()
                                                    )
                                                    .fill(egui::Color32::from_rgb(30, 30, 60))
                                                    .stroke(egui::Stroke::new(1.0 * ui_scale, neon_cyan))
                                                    .rounding(egui::Rounding::same(6.0 * ui_scale))
                                                ).clicked() {
                                                    self.show_advanced = true;
                                                }
                                                
                                                ui.add_space(10.0 * ui_scale);
                                                
                                                // About button
                                                if ui.add_sized(
                                                    [100.0 * ui_scale, 30.0 * ui_scale],
                                                    egui::Button::new(
                                                        egui::RichText::new("ℹ INFO")
                                                            .size(12.0 * text_scale)
                                                            .color(neon_green)
                                                            .monospace()
                                                    )
                                                    .fill(egui::Color32::from_rgb(30, 60, 30))
                                                    .stroke(egui::Stroke::new(1.0 * ui_scale, neon_green))
                                                    .rounding(egui::Rounding::same(6.0 * ui_scale))
                                                ).clicked() {
                                                    self.show_about = true;
                                                }
                                                
                                                // Version and branding
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    ui.label(egui::RichText::new("v0.1.1")
                                                        .size(10.0 * text_scale)
                                                        .color(neon_purple)
                                                        .monospace());
                                                    ui.add_space(5.0 * ui_scale);
                                                    ui.label(egui::RichText::new("▣")
                                                        .size(14.0 * text_scale)
                                                        .color(neon_pink));
                                                    ui.add_space(5.0 * ui_scale);
                                                    ui.label(egui::RichText::new("YT-DLER")
                                                        .size(11.0 * text_scale)
                                                        .color(neon_pink)
                                                        .monospace());
                                                });
                                            });
                                        });
                                });
                                ui.add_space(left_margin);
                            });
                        },
                    );
                },
            );
        });
    }

    /// Render progress section with detailed progress bars and responsive scaling
    /// 
    /// Expected to be called by: render_main_ui when operation is active
    /// Last Change Made: Added responsive scaling parameters for UI elements and text
    fn render_progress_section(&mut self, ui: &mut egui::Ui, ui_scale: f32, text_scale: f32) {
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(25, 25, 50))
            .rounding(egui::Rounding::same(12.0 * ui_scale))
            .inner_margin(egui::Margin::same(20.0 * ui_scale))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Status icon based on operation state
                    let (icon, color) = match self.operation_state {
                        OperationState::Downloading => ("⬇️", egui::Color32::from_rgb(0, 255, 255)),
                        OperationState::Encoding => ("🔄", egui::Color32::from_rgb(255, 255, 0)),
                        OperationState::Complete => ("✅", egui::Color32::from_rgb(0, 255, 0)),
                        OperationState::Error => ("❌", egui::Color32::from_rgb(255, 0, 0)),
                        OperationState::Cancelled => ("⏹️", egui::Color32::from_rgb(128, 128, 128)),
                        _ => ("⏳", egui::Color32::from_rgb(255, 255, 255)),
                    };
                    
                    ui.label(egui::RichText::new(icon).size(20.0 * text_scale));
                    ui.add_space(10.0 * ui_scale);
                    
                    ui.vertical(|ui| {
                        // Operation status
                        ui.label(egui::RichText::new(format!("Status: {}", self.format_operation_status()))
                            .size(16.0 * text_scale)
                            .color(color));
                        
                        // Detailed status message
                        ui.label(egui::RichText::new(&self.status_message)
                            .size(12.0 * text_scale)
                            .color(egui::Color32::LIGHT_GRAY));
                    });
                });
                
                ui.add_space(15.0 * ui_scale);
                
                // Download progress bar
                if let Ok(download_progress) = self.download_progress.lock() {
                    if let Some(ref progress) = *download_progress {
                        ui.label(egui::RichText::new("Download Progress:")
                            .size(14.0 * text_scale)
                            .color(egui::Color32::from_rgb(0, 255, 255)));
                        
                        let progress_bar = egui::ProgressBar::new(progress.progress as f32)
                            .text(format!("{:.1}%", progress.progress * 100.0))
                            .fill(egui::Color32::from_rgb(0, 200, 255));
                        
                        ui.add_sized([ui.available_width(), 20.0 * ui_scale], progress_bar);
                        
                        if !progress.message.is_empty() {
                            ui.label(egui::RichText::new(&progress.message)
                                .size(10.0 * text_scale)
                                .color(egui::Color32::LIGHT_GRAY));
                        }
                        
                        ui.add_space(10.0 * ui_scale);
                    }
                }
                
                // Encoding progress bar
                if let Ok(encoding_progress) = self.encoding_progress.lock() {
                    if let Some(ref progress) = *encoding_progress {
                        ui.label(egui::RichText::new("Encoding Progress:")
                            .size(14.0 * text_scale)
                            .color(egui::Color32::from_rgb(255, 255, 0)));
                        
                        let progress_bar = egui::ProgressBar::new(progress.progress as f32)
                            .text(format!("{:.1}%", progress.progress * 100.0))
                            .fill(egui::Color32::from_rgb(255, 200, 0));
                        
                        ui.add_sized([ui.available_width(), 20.0 * ui_scale], progress_bar);
                        
                        if !progress.message.is_empty() {
                            ui.label(egui::RichText::new(&progress.message)
                                .size(10.0 * text_scale)
                                .color(egui::Color32::LIGHT_GRAY));
                        }
                    }
                }
            });
    }

    /// Render action buttons with synth wave styling and responsive scaling
    /// 
    /// Expected to be called by: render_main_ui
    /// Last Change Made: Added responsive scaling for button sizes and text
    fn render_action_buttons(&mut self, ui: &mut egui::Ui, ui_scale: f32, text_scale: f32) {
        // Synth wave neon colors
        let neon_pink = egui::Color32::from_rgb(255, 20, 147);
        let neon_cyan = egui::Color32::from_rgb(0, 255, 255);
        let neon_green = egui::Color32::from_rgb(57, 255, 20);
        
        egui::Frame::none()
            .fill(egui::Color32::from_rgb(20, 20, 40))
            .stroke(egui::Stroke::new(1.5 * ui_scale, neon_pink))
            .rounding(egui::Rounding::same(12.0 * ui_scale))
            .inner_margin(egui::Margin::same(20.0 * ui_scale))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let can_start = self.operation_state == OperationState::Idle && !self.url.is_empty();
                    let can_cancel = matches!(self.operation_state, OperationState::Downloading | OperationState::Encoding);
                    let can_reset = matches!(self.operation_state, OperationState::Complete | OperationState::Error | OperationState::Cancelled);

                    let start_text = if self.download_only { "► DOWNLOAD" } else { "► EXECUTE" };
                    
                    // Primary action button
                    if ui.add_sized(
                        [180.0 * ui_scale, 50.0 * ui_scale],
                        egui::Button::new(egui::RichText::new(start_text)
                            .size(16.0 * text_scale)
                            .color(if can_start { egui::Color32::WHITE } else { egui::Color32::GRAY })
                            .monospace())
                        .fill(if can_start { 
                            egui::Color32::from_rgb(80, 20, 60) 
                        } else { 
                            egui::Color32::from_rgb(40, 40, 40) 
                        })
                        .stroke(egui::Stroke::new(2.0 * ui_scale, if can_start { neon_pink } else { egui::Color32::GRAY }))
                        .rounding(egui::Rounding::same(8.0 * ui_scale))
                    ).clicked() && can_start {
                        self.start_download();
                    }

                    ui.add_space(15.0 * ui_scale);

                    // Cancel/Abort button
                    if ui.add_sized(
                        [120.0 * ui_scale, 50.0 * ui_scale],
                        egui::Button::new(egui::RichText::new("■ ABORT")
                            .size(14.0 * text_scale)
                            .color(if can_cancel { egui::Color32::WHITE } else { egui::Color32::GRAY })
                            .monospace())
                        .fill(if can_cancel { 
                            egui::Color32::from_rgb(20, 60, 80) 
                        } else { 
                            egui::Color32::from_rgb(40, 40, 40) 
                        })
                        .stroke(egui::Stroke::new(2.0 * ui_scale, if can_cancel { neon_cyan } else { egui::Color32::GRAY }))
                        .rounding(egui::Rounding::same(8.0 * ui_scale))
                    ).clicked() && can_cancel {
                        self.cancel_operation();
                    }

                    ui.add_space(15.0 * ui_scale);

                    // Reset button
                    if ui.add_sized(
                        [120.0 * ui_scale, 50.0 * ui_scale],
                        egui::Button::new(egui::RichText::new("◉ RESET")
                            .size(14.0 * text_scale)
                            .color(if can_reset { egui::Color32::WHITE } else { egui::Color32::GRAY })
                            .monospace())
                        .fill(if can_reset { 
                            egui::Color32::from_rgb(20, 80, 40) 
                        } else { 
                            egui::Color32::from_rgb(40, 40, 40) 
                        })
                        .stroke(egui::Stroke::new(2.0 * ui_scale, if can_reset { neon_green } else { egui::Color32::GRAY }))
                        .rounding(egui::Rounding::same(8.0 * ui_scale))
                    ).clicked() && can_reset {
                        self.reset_state();
                    }
                });
                
                ui.add_space(15.0 * ui_scale);
                
                // Status indicator line
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("◊")
                        .size(12.0 * text_scale)
                        .color(neon_cyan));
                    ui.label(egui::RichText::new("SYSTEM STATUS:")
                        .size(12.0 * text_scale)
                        .color(neon_cyan)
                        .monospace());
                    
                    let status_text = match self.operation_state {
                        OperationState::Idle => "READY FOR NEURAL LINK",
                        OperationState::Downloading => "DOWNLOADING DATA STREAM",
                        OperationState::Encoding => "PROCESSING MATRIX",
                        OperationState::Complete => "OPERATION COMPLETE",
                        OperationState::Error => "ERROR IN MATRIX",
                        OperationState::Cancelled => "OPERATION TERMINATED",
                    };
                    
                    let status_color = match self.operation_state {
                        OperationState::Idle => neon_green,
                        OperationState::Downloading => neon_cyan,
                        OperationState::Encoding => egui::Color32::from_rgb(255, 255, 0),
                        OperationState::Complete => neon_green,
                        OperationState::Error => neon_pink,
                        OperationState::Cancelled => egui::Color32::GRAY,
                    };
                    
                    ui.label(egui::RichText::new(status_text)
                        .size(11.0 * text_scale)
                        .color(status_color)
                        .monospace());
                });
            });
    }

    /// Format preset display name with icons
    /// 
    /// Expected to be called by: preset dropdown rendering
    /// Last Change Made: Added icons and better formatting for presets including Custom variant
    fn format_preset_display(preset: &EncodingPreset) -> String {
        match preset {
            EncodingPreset::Mp4Adaptive => "🧠 Adaptive (Source Quality)".to_string(),
            EncodingPreset::Mp4_1080p => "🎯 MP4 1080p".to_string(),
            EncodingPreset::Mp4_720p => "📺 MP4 720p".to_string(),
            EncodingPreset::Mp4_480p => "📱 MP4 480p".to_string(),
            EncodingPreset::Mp4_1440p => "🖥️ MP4 1440p".to_string(),
            EncodingPreset::Mp4_4k => "🖼️ MP4 4K".to_string(),
            EncodingPreset::Webm720p => "🌐 WebM 720p".to_string(),
            EncodingPreset::Webm1080p => "🌐 WebM 1080p".to_string(),
            EncodingPreset::AudioOnlyMp3 => "🎵 Audio MP3".to_string(),
            EncodingPreset::AudioOnlyAac => "🎶 Audio AAC".to_string(),
            EncodingPreset::Custom(profile) => format!("⚙️ Custom ({})", profile.name),
        }
    }

    /// Format operation status for display
    /// 
    /// Expected to be called by: progress section rendering
    /// Last Change Made: Better status text formatting
    fn format_operation_status(&self) -> String {
        match self.operation_state {
            OperationState::Idle => "Ready".to_string(),
            OperationState::Downloading => "Downloading".to_string(),
            OperationState::Encoding => "Encoding".to_string(),
            OperationState::Complete => "Complete".to_string(),
            OperationState::Error => "Error".to_string(),
            OperationState::Cancelled => "Cancelled".to_string(),
        }
    }

    /// Format bytes for human-readable display
    /// 
    /// Expected to be called by: progress bar rendering
    /// Last Change Made: Human-readable byte formatting
    fn format_bytes(&self, bytes: u64) -> String {
        const UNITS: &[&str] = &["B", "KB", "MB", "GB"];
        let mut size = bytes as f64;
        let mut unit_index = 0;
        
        while size >= 1024.0 && unit_index < UNITS.len() - 1 {
            size /= 1024.0;
            unit_index += 1;
        }
        
        if unit_index == 0 {
            format!("{} {}", bytes, UNITS[unit_index])
        } else {
            format!("{:.1} {}", size, UNITS[unit_index])
        }
    }

    /// Render advanced settings window with modern styling
    /// 
    /// Expected to be called by: Advanced settings button
    /// Last Change Made: Advanced configuration UI with modern styling
    fn render_advanced_window(&mut self, ctx: &egui::Context) {
        let mut is_open = self.show_advanced;
        egui::Window::new("⚙️ Advanced Settings")
            .open(&mut is_open)
            .resizable(true)
            .default_width(400.0)
            .default_height(300.0)
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                
                // Download Options Section
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(35, 35, 60))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(15.0))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("📥 Download Options")
                            .size(16.0)
                            .color(egui::Color32::from_rgb(0, 255, 255)));
                        ui.add_space(8.0);
                        
                        ui.checkbox(&mut self.config.download.download_subtitles, "📝 Download subtitles");
                        ui.checkbox(&mut self.config.download.download_thumbnail, "🖼️ Download thumbnail");
                    });
                
                ui.add_space(15.0);
                
                // Encoding Options Section
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(35, 35, 60))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(15.0))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("🎬 Encoding Options")
                            .size(16.0)
                            .color(egui::Color32::from_rgb(0, 255, 255)));
                        ui.add_space(8.0);
                        
                        ui.checkbox(&mut self.config.encoding.two_pass_encoding, "🎯 Two-pass encoding (slower, better quality)");
                        
                        ui.horizontal(|ui| {
                            ui.label("⚡ Hardware acceleration:");
                            egui::ComboBox::from_id_source("hw_accel")
                                .selected_text(&self.config.encoding.hardware_acceleration)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut self.config.encoding.hardware_acceleration, "auto".to_string(), "🤖 Auto");
                                    ui.selectable_value(&mut self.config.encoding.hardware_acceleration, "nvidia".to_string(), "🟢 NVIDIA");
                                    ui.selectable_value(&mut self.config.encoding.hardware_acceleration, "amd".to_string(), "🔴 AMD");
                                    ui.selectable_value(&mut self.config.encoding.hardware_acceleration, "intel".to_string(), "🔵 Intel");
                                    ui.selectable_value(&mut self.config.encoding.hardware_acceleration, "none".to_string(), "❌ None");
                                });
                        });
                        
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label("🧵 Encoding threads:");
                            ui.add(egui::DragValue::new(&mut self.config.encoding.encoding_threads)
                                .clamp_range(0..=16)
                                .speed(1));
                        });
                    });
                
                ui.add_space(15.0);
                
                // Output Options Section
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(35, 35, 60))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(15.0))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("💾 Output Options")
                            .size(16.0)
                            .color(egui::Color32::from_rgb(0, 255, 255)));
                        ui.add_space(8.0);
                        
                        ui.checkbox(&mut self.config.output.create_channel_subdirs, "📁 Create channel subdirectories");
                        ui.checkbox(&mut self.config.output.keep_original_after_encoding, "🔄 Keep original after encoding");
                        ui.checkbox(&mut self.config.output.overwrite_existing, "⚠️ Overwrite existing files");
                    });
                
                ui.add_space(20.0);
                
                // Save/Reset buttons
                ui.horizontal(|ui| {
                    if ui.add_sized([100.0, 35.0], egui::Button::new("💾 Save")).clicked() {
                        // TODO: Save configuration
                        self.show_advanced = false;
                    }
                    
                    ui.add_space(10.0);
                    
                    if ui.add_sized([100.0, 35.0], egui::Button::new("🔄 Reset")).clicked() {
                        // TODO: Reset to defaults
                    }
                });
            });
        self.show_advanced = is_open;
    }

    /// Render about window with modern styling
    /// 
    /// Expected to be called by: About button
    /// Last Change Made: About dialog with application information and modern styling
    fn render_about_window(&mut self, ctx: &egui::Context) {
        let mut is_open = self.show_about;
        egui::Window::new("ℹ️ About")
            .open(&mut is_open)
            .resizable(false)
            .default_width(450.0)
            .show(ctx, |ui| {
                // App header
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("🎬").size(48.0));
                    ui.add_space(15.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("YouTube Downloader & Encoder")
                            .size(20.0)
                            .color(egui::Color32::from_rgb(255, 255, 255)));
                        ui.label(egui::RichText::new("Version 0.1.1")
                            .size(14.0)
                            .color(egui::Color32::from_rgb(200, 200, 200)));
                    });
                });
                
                ui.add_space(20.0);
                
                // Description
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(35, 35, 60))
                    .rounding(egui::Rounding::same(8.0))
                    .inner_margin(egui::Margin::same(15.0))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("A modern Rust-based application for downloading and encoding YouTube videos with adaptive quality preservation.")
                            .size(12.0)
                            .color(egui::Color32::from_rgb(200, 200, 200)));
                    });
                
                ui.add_space(15.0);
                
                // Features
                ui.label(egui::RichText::new("✨ Features")
                    .size(16.0)
                    .color(egui::Color32::from_rgb(0, 255, 255)));
                ui.add_space(5.0);
                
                let features = [
                    "🎯 Adaptive encoding that preserves source quality",
                    "⚡ High-quality downloads up to 4K resolution", 
                    "🔄 Smart fallback strategies for reliability",
                    "🎨 Multiple encoding presets for different needs",
                    "📱 Modern responsive user interface",
                    "⚙️ Hardware acceleration support",
                ];
                
                for feature in features {
                    ui.label(egui::RichText::new(feature)
                        .size(11.0)
                        .color(egui::Color32::from_rgb(200, 200, 200)));
                }
                
                ui.add_space(15.0);
                
                // Technology stack
                ui.label(egui::RichText::new("🛠️ Built With")
                    .size(16.0)
                    .color(egui::Color32::from_rgb(0, 255, 255)));
                ui.add_space(5.0);
                
                let technologies = [
                    ("🦀", "Rust programming language"),
                    ("📺", "yt-dlp for video downloading"),
                    ("🎬", "FFmpeg for video encoding"),
                    ("🖥️", "egui for the user interface"),
                    ("⚡", "Tokio async runtime"),
                ];
                
                for (icon, tech) in technologies {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(icon).size(14.0));
                        ui.label(egui::RichText::new(tech)
                            .size(11.0)
                            .color(egui::Color32::from_rgb(200, 200, 200)));
                    });
                }
                
                ui.add_space(20.0);
                
                // Footer
                ui.separator();
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("Built with ❤️ in Rust")
                            .size(12.0)
                            .color(egui::Color32::from_rgb(200, 200, 200)));
                    });
                });
            });
        self.show_about = is_open;
    }
}

impl eframe::App for YtDlerGui {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Update state from background operations
        self.update_from_progress();

        // Request frequent repaints for smooth progress updates
        if self.operation_state != OperationState::Idle && self.operation_state != OperationState::Complete && self.operation_state != OperationState::Error {
            // Force more frequent repaints to keep progress bar updated
            ctx.request_repaint_after(Duration::from_millis(50));
        }

        // Render UI
        self.render_main_ui(ctx);

        // Render modal windows
        if self.show_advanced {
            self.render_advanced_window(ctx);
        }

        if self.show_about {
            self.render_about_window(ctx);
        }
    }

    fn save(&mut self, _storage: &mut dyn eframe::Storage) {
        // Save configuration when app closes
        let _ = self.config.save();
    }
}

/// Run the GUI application
/// 
/// Expected to be called by: Main function
/// Last Change Made: Added Tokio runtime context for async operations
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    // Create a Tokio runtime for async operations
    let rt = tokio::runtime::Runtime::new()?;
    
    // Run the GUI within the Tokio runtime context
    rt.block_on(async {
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([800.0, 600.0])
                .with_min_inner_size([600.0, 400.0])
                .with_title("YouTube Downloader & Encoder"),
            ..Default::default()
        };

        eframe::run_native(
            "yt-dler",
            options,
            Box::new(|cc| Box::new(YtDlerGui::new(cc))),
        )
    })?;

    Ok(())
}
