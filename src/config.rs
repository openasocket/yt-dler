/*!
 * Configuration management for YouTube Downloader and Encoder
 * 
 * Last Change Made: Complete configuration structure with serialization support
 * and default values for all settings. Includes file-based persistence.
 */

use crate::error::{Result, YtDlerError};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Main configuration structure for the application
/// 
/// Expected to be used by: All modules requiring configuration settings
/// Last Change Made: Comprehensive config with download, encoding, and UI settings
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Download settings
    pub download: DownloadConfig,
    
    /// Encoding settings
    pub encoding: EncodingConfig,
    
    /// Output settings
    pub output: OutputConfig,
    
    /// UI settings
    pub ui: UiConfig,
    
    /// Advanced settings
    pub advanced: AdvancedConfig,
}

/// Download-specific configuration
/// 
/// Expected to be used by: Downloader module
/// Last Change Made: Download settings including quality preferences and retry logic
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadConfig {
    /// Preferred video quality
    pub preferred_quality: String,
    
    /// Maximum number of retries
    pub max_retries: u32,
    
    /// Timeout in seconds
    pub timeout_seconds: u64,
    
    /// Download subtitle files
    pub download_subtitles: bool,
    
    /// Subtitle languages (empty for all available)
    pub subtitle_languages: Vec<String>,
    
    /// Download thumbnail
    pub download_thumbnail: bool,
    
    /// Use cookies file
    pub cookies_file: Option<PathBuf>,
    
    /// Additional yt-dlp arguments
    pub ytdlp_args: Vec<String>,
}

impl Default for DownloadConfig {
    fn default() -> Self {
        Self {
            preferred_quality: "best".to_string(),
            max_retries: 3,
            timeout_seconds: 300,
            download_subtitles: false,
            subtitle_languages: vec![],
            download_thumbnail: true,
            cookies_file: None,
            ytdlp_args: vec![
                // Primary bypass strategy - web_embedded client (most reliable for protected content)
                "--user-agent".to_string(),
                "Mozilla/5.0".to_string(),
                "--extractor-args".to_string(),
                "youtube:player_client=web_embedded".to_string(),
                
                // Network resilience and retry strategy
                "--sleep-interval".to_string(),
                "1".to_string(),
                "--max-sleep-interval".to_string(),
                "5".to_string(), 
                "--retries".to_string(),
                "10".to_string(),
                "--fragment-retries".to_string(),
                "10".to_string(),
                
                // Additional bypass options
                "--no-check-certificate".to_string(),
                "--prefer-free-formats".to_string(),
            ],
        }
    }
}

/// Encoding-specific configuration
/// 
/// Expected to be used by: Encoder module
/// Last Change Made: Encoding settings with quality presets and codec options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncodingConfig {
    /// Default encoding profile
    pub default_profile: String,
    
    /// FFmpeg binary path (auto-detect if None)
    pub ffmpeg_path: Option<PathBuf>,
    
    /// Hardware acceleration (auto, nvidia, amd, intel, none)
    pub hardware_acceleration: String,
    
    /// Number of threads for encoding (0 for auto)
    pub encoding_threads: u32,
    
    /// Two-pass encoding for better quality
    pub two_pass_encoding: bool,
    
    /// Additional FFmpeg arguments
    pub ffmpeg_args: Vec<String>,
}

/// Output-specific configuration
/// 
/// Expected to be used by: Both downloader and encoder for file management
/// Last Change Made: Output settings including paths, naming, and cleanup options
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutputConfig {
    /// Default output directory
    pub output_directory: PathBuf,
    
    /// File naming template
    pub filename_template: String,
    
    /// Overwrite existing files
    pub overwrite_existing: bool,
    
    /// Create subdirectories by channel
    pub create_channel_subdirs: bool,
    
    /// Keep original files after encoding
    pub keep_original_after_encoding: bool,
}

/// UI-specific configuration
/// 
/// Expected to be used by: GUI module
/// Last Change Made: UI settings for window state, theme, and user preferences
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    /// Window width
    pub window_width: f32,
    
    /// Window height
    pub window_height: f32,
    
    /// Dark mode enabled
    pub dark_mode: bool,
    
    /// Show advanced options
    pub show_advanced_options: bool,
    
    /// Auto-save settings
    pub auto_save_settings: bool,
    
    /// Remember window position
    pub remember_window_position: bool,
    
    /// Window position (x, y)
    pub window_position: Option<(f32, f32)>,
}

/// Advanced configuration options
/// 
/// Expected to be used by: Power users and debugging scenarios
/// Last Change Made: Advanced settings for logging, debugging, and performance tuning
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedConfig {
    /// Log level (trace, debug, info, warn, error)
    pub log_level: String,
    
    /// Log to file
    pub log_to_file: bool,
    
    /// Log file path
    pub log_file_path: Option<PathBuf>,
    
    /// Cleanup temporary files
    pub cleanup_temp_files: bool,
    
    /// Maximum concurrent downloads
    pub max_concurrent_downloads: u32,
    
    /// Enable debug mode
    pub debug_mode: bool,
    
    /// Custom user agent
    pub user_agent: Option<String>,
    
    /// Proxy settings
    pub proxy: Option<String>,
}

impl Default for Config {
    /// Create default configuration
    /// 
    /// Expected to be called by: Initial setup, configuration reset
    /// Last Change Made: Sensible defaults for all configuration options
    fn default() -> Self {
        let downloads_dir = dirs::download_dir()
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")))
            .join("YouTube Downloads");

        Self {
            download: DownloadConfig::default(),
            encoding: EncodingConfig {
                default_profile: "mp4_1080p".to_string(),
                ffmpeg_path: None,
                hardware_acceleration: "auto".to_string(),
                encoding_threads: 0,
                two_pass_encoding: false,
                ffmpeg_args: vec![],
            },
            output: OutputConfig {
                output_directory: downloads_dir,
                filename_template: "%(title)s.%(ext)s".to_string(),
                overwrite_existing: false,
                create_channel_subdirs: false,
                keep_original_after_encoding: false,
            },
            ui: UiConfig {
                window_width: 800.0,
                window_height: 600.0,
                dark_mode: true,
                show_advanced_options: false,
                auto_save_settings: true,
                remember_window_position: true,
                window_position: None,
            },
            advanced: AdvancedConfig {
                log_level: "info".to_string(),
                log_to_file: false,
                log_file_path: None,
                cleanup_temp_files: true,
                max_concurrent_downloads: 3,
                debug_mode: false,
                user_agent: None,
                proxy: None,
            },
        }
    }
}

impl Config {
    /// Load configuration from file or create default
    /// 
    /// Expected to be called by: Application startup, configuration refresh
    /// Last Change Made: Configuration loading with fallback to defaults
    pub fn load_or_default() -> Result<Self> {
        match Self::load() {
            Ok(config) => Ok(config),
            Err(_) => {
                let config = Self::default();
                let _ = config.save(); // Best effort save
                Ok(config)
            }
        }
    }

    /// Load configuration from file
    /// 
    /// Expected to be called by: load_or_default(), explicit config reload
    /// Last Change Made: Configuration file loading with error handling
    pub fn load() -> Result<Self> {
        let config_path = Self::config_file_path()?;
        
        if !config_path.exists() {
            return Err(YtDlerError::Config {
                message: "Configuration file not found".to_string(),
            });
        }

        let config_content = std::fs::read_to_string(&config_path)?;
        let config: Self = toml::from_str(&config_content)
            .map_err(|e| YtDlerError::Config {
                message: format!("Failed to parse configuration: {}", e),
            })?;

        Ok(config)
    }

    /// Save configuration to file
    /// 
    /// Expected to be called by: Settings changes, application shutdown
    /// Last Change Made: Configuration persistence with directory creation
    pub fn save(&self) -> Result<()> {
        let config_path = Self::config_file_path()?;
        
        if let Some(parent) = config_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let config_content = toml::to_string_pretty(self)
            .map_err(|e| YtDlerError::Config {
                message: format!("Failed to serialize configuration: {}", e),
            })?;

        std::fs::write(&config_path, config_content)?;
        Ok(())
    }

    /// Get the configuration file path
    /// 
    /// Expected to be called by: load(), save(), config management functions
    /// Last Change Made: Platform-appropriate config file location
    fn config_file_path() -> Result<PathBuf> {
        let project_dirs = ProjectDirs::from("com", "ytdler", "yt-dler")
            .ok_or_else(|| YtDlerError::Config {
                message: "Unable to determine config directory".to_string(),
            })?;

        Ok(project_dirs.config_dir().join("config.toml"))
    }

    /// Validate configuration settings
    /// 
    /// Expected to be called by: load(), save(), settings validation
    /// Last Change Made: Configuration validation with detailed error messages
    pub fn validate(&self) -> Result<()> {
        // Validate download settings
        if self.download.max_retries > 10 {
            return Err(YtDlerError::Config {
                message: "Max retries cannot exceed 10".to_string(),
            });
        }

        if self.download.timeout_seconds < 10 || self.download.timeout_seconds > 3600 {
            return Err(YtDlerError::Config {
                message: "Timeout must be between 10 and 3600 seconds".to_string(),
            });
        }

        // Validate encoding settings
        if self.encoding.encoding_threads > 64 {
            return Err(YtDlerError::Config {
                message: "Encoding threads cannot exceed 64".to_string(),
            });
        }

        // Validate output settings
        if !self.output.output_directory.exists() {
            std::fs::create_dir_all(&self.output.output_directory)?;
        }

        // Validate advanced settings
        if self.advanced.max_concurrent_downloads == 0 || self.advanced.max_concurrent_downloads > 10 {
            return Err(YtDlerError::Config {
                message: "Max concurrent downloads must be between 1 and 10".to_string(),
            });
        }

        Ok(())
    }

    /// Reset configuration to defaults
    /// 
    /// Expected to be called by: Settings reset functionality
    /// Last Change Made: Configuration reset with automatic save
    pub fn reset_to_defaults(&mut self) -> Result<()> {
        *self = Self::default();
        self.save()
    }
}

/// Convenience property for accessing cleanup setting
impl Config {
    pub fn cleanup_after_encoding(&self) -> bool {
        !self.output.keep_original_after_encoding
    }
}

// finished code
