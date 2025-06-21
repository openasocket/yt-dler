/*!
 * YouTube Downloader and Encoder Library
 * 
 * Last Change Made: Initial library structure with core modules for video downloading,
 * encoding, and configuration management. This provides the foundation for both CLI and GUI interfaces.
 */

pub mod config;
pub mod downloader;
pub mod encoder;
pub mod error;
pub mod gui;
pub mod progress;
pub mod utils;

pub use config::Config;
pub use downloader::{Downloader, VideoInfo, VideoQuality};
pub use encoder::{Encoder, EncodingProfile, EncodingPreset};
pub use error::{YtDlerError, Result};
pub use progress::ProgressReporter;

use std::path::PathBuf;

/// Core application state and functionality
/// 
/// This struct manages the overall application state and coordinates between
/// downloading and encoding operations. Expected to be called by both CLI and GUI interfaces.
#[derive(Debug, Clone)]
pub struct YtDler {
    pub config: Config,
    pub downloader: Downloader,
    pub encoder: Encoder,
}

impl YtDler {
    /// Create a new YtDler instance
    /// 
    /// Expected to be called by: Main application, CLI, GUI initialization
    /// Last Change Made: Constructor with async downloader initialization
    pub async fn new() -> Result<Self> {
        let config = Config::load_or_default()?;
        let downloader = Downloader::new().await?;
        let encoder = Encoder::new(&config)?;

        Ok(Self {
            config,
            downloader,
            encoder,
        })
    }

    /// Create a new YtDler instance with custom configuration
    /// 
    /// Expected to be called by: tests, custom initialization scenarios
    /// Last Change Made: Constructor with custom config parameter and async downloader
    pub async fn with_config(config: Config) -> Result<Self> {
        let downloader = Downloader::new().await?;
        let encoder = Encoder::new(&config)?;

        Ok(Self {
            config,
            downloader,
            encoder,
        })
    }

    /// Download a video from YouTube URL
    /// 
    /// Expected to be called by: CLI download command, GUI download button handler
    /// Last Change Made: Added quality parameter for proper quality selection through fallback strategies
    /// Expected to be called by: CLI and GUI applications
    pub async fn download_video(
        &self,
        url: &str,
        output_dir: &PathBuf,
        quality: Option<VideoQuality>,
        progress_reporter: Option<Box<dyn ProgressReporter + Send + Sync>>,
    ) -> Result<PathBuf> {
        let output_file = self.downloader.generate_output_path(url, output_dir).await?;
        self.downloader
            .download_video_with_fallback(url, &output_file, quality.as_ref(), progress_reporter)
            .await?;
        Ok(output_file)
    }

    /// Get video information without downloading
    /// 
    /// Expected to be called by: CLI info command, GUI preview functionality
    /// Last Change Made: Method to fetch video metadata for preview/info display
    pub async fn get_video_info(&self, url: &str) -> Result<VideoInfo> {
        self.downloader.get_info(url).await
    }

    /// Encode a video file with specified profile
    /// 
    /// Expected to be called by: CLI encode command, GUI encode button handler
    /// Last Change Made: Updated trait bounds to accept Send + Sync
    pub async fn encode_video(
        &self,
        input_path: &PathBuf,
        output_path: Option<PathBuf>,
        profile: EncodingProfile,
        progress_reporter: Option<Box<dyn ProgressReporter + Send + Sync>>,
    ) -> Result<PathBuf> {
        self.encoder
            .encode(input_path, output_path, profile, progress_reporter)
            .await
    }

    /// Download and optionally encode a video in one operation
    /// 
    /// Expected to be called by: CLI combined operations, GUI one-click download+encode
    /// Last Change Made: Added separate progress reporters for download and encoding phases
    /// Expected to be called by: GUI encode button, CLI encode command  
    pub async fn download_and_encode(
        &self,
        url: &str,
        output_dir: &PathBuf,
        quality: Option<VideoQuality>,
        preset: Option<EncodingPreset>,
        download_progress_reporter: Option<Box<dyn ProgressReporter + Send + Sync>>,
        encoding_progress_reporter: Option<Box<dyn ProgressReporter + Send + Sync>>,
    ) -> Result<PathBuf> {
        // Download video first
        let download_result = self.downloader
            .download_video_with_fallback(url, &self.downloader.generate_output_path(url, output_dir).await?, quality.as_ref(), download_progress_reporter)
            .await?;
        let output_file = download_result.output_path;
        
        // Encode if preset specified
        if let Some(preset) = preset {
            let encoding_result = self
                .encode_video(&output_file, None, preset.to_profile(), encoding_progress_reporter)
                .await?;
            
            // Clean up original download if encoding succeeded
            if self.config.cleanup_after_encoding() {
                let _ = std::fs::remove_file(&output_file);
            }
            
            Ok(encoding_result)
        } else {
            Ok(output_file)
        }
    }
}

// Note: Default implementation removed because YtDler::new() is async
// Users should call YtDler::new().await instead
