/*!
 * Video encoder using FFmpeg
 * 
 * Last Change Made: Complete FFmpeg-based encoder with preset profiles,
 * hardware acceleration support, and progress tracking.
 */

use crate::config::Config;
use crate::error::{Result, YtDlerError};
use crate::progress::{ProgressInfo, ProgressReporter};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tokio::process::Command as AsyncCommand;

/// Encoding profile configuration
/// 
/// Expected to be used by: CLI encoding options, GUI encoding presets
/// Last Change Made: Comprehensive encoding profile with codec and quality settings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct EncodingProfile {
    pub name: String,
    pub container: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub video_bitrate: Option<String>,
    pub audio_bitrate: Option<String>,
    pub resolution: Option<String>,
    pub framerate: Option<String>,
    pub quality: Option<String>,
    pub additional_args: Vec<String>,
}

/// Pre-defined encoding presets
/// 
/// Expected to be used by: Quick encoding options, default configurations
/// Last Change Made: Standard encoding presets for common use cases
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EncodingPreset {
    Mp4_480p,
    Mp4_720p,
    Mp4_1080p,
    Mp4_1440p,
    Mp4_4k,
    Webm720p,
    Webm1080p,
    AudioOnlyMp3,
    AudioOnlyAac,
    /// Adaptive MP4 that maintains source resolution and quality
    Mp4Adaptive,
    Custom(EncodingProfile),
}

impl EncodingPreset {
    /// Convert preset to encoding profile
    /// 
    /// Expected to be called by: Encoding operations, profile selection
    /// Last Change Made: Preset to profile conversion with optimized settings
    pub fn to_profile(&self) -> EncodingProfile {
        match self {
            EncodingPreset::Mp4_480p => EncodingProfile {
                name: "MP4 480p".to_string(),
                container: "mp4".to_string(),
                video_codec: "libx264".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: Some("1000k".to_string()),
                audio_bitrate: Some("128k".to_string()),
                resolution: Some("854x480".to_string()),
                framerate: None,
                quality: Some("23".to_string()),
                additional_args: vec!["-preset".to_string(), "fast".to_string()],
            },
            EncodingPreset::Mp4_720p => EncodingProfile {
                name: "MP4 720p".to_string(),
                container: "mp4".to_string(),
                video_codec: "libx264".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: Some("2500k".to_string()),
                audio_bitrate: Some("192k".to_string()),
                resolution: Some("1280x720".to_string()),
                framerate: None,
                quality: Some("23".to_string()),
                additional_args: vec!["-preset".to_string(), "fast".to_string()],
            },
            EncodingPreset::Mp4_1080p => EncodingProfile {
                name: "MP4 1080p".to_string(),
                container: "mp4".to_string(),
                video_codec: "libx264".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: Some("5000k".to_string()),
                audio_bitrate: Some("192k".to_string()),
                resolution: Some("1920x1080".to_string()),
                framerate: None,
                quality: Some("23".to_string()),
                additional_args: vec!["-preset".to_string(), "fast".to_string()],
            },
            EncodingPreset::Mp4_1440p => EncodingProfile {
                name: "MP4 1440p".to_string(),
                container: "mp4".to_string(),
                video_codec: "libx264".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: Some("10000k".to_string()),
                audio_bitrate: Some("256k".to_string()),
                resolution: Some("2560x1440".to_string()),
                framerate: None,
                quality: Some("22".to_string()),
                additional_args: vec!["-preset".to_string(), "slow".to_string()],
            },
            EncodingPreset::Mp4_4k => EncodingProfile {
                name: "MP4 4K".to_string(),
                container: "mp4".to_string(),
                video_codec: "libx264".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: Some("20000k".to_string()),
                audio_bitrate: Some("256k".to_string()),
                resolution: Some("3840x2160".to_string()),
                framerate: None,
                quality: Some("22".to_string()),
                additional_args: vec!["-preset".to_string(), "slow".to_string()],
            },
            EncodingPreset::Webm720p => EncodingProfile {
                name: "WebM 720p".to_string(),
                container: "webm".to_string(),
                video_codec: "libvp9".to_string(),
                audio_codec: "libopus".to_string(),
                video_bitrate: Some("1800k".to_string()),
                audio_bitrate: Some("128k".to_string()),
                resolution: Some("1280x720".to_string()),
                framerate: None,
                quality: Some("31".to_string()),
                additional_args: vec![],
            },
            EncodingPreset::Webm1080p => EncodingProfile {
                name: "WebM 1080p".to_string(),
                container: "webm".to_string(),
                video_codec: "libvp9".to_string(),
                audio_codec: "libopus".to_string(),
                video_bitrate: Some("3600k".to_string()),
                audio_bitrate: Some("192k".to_string()),
                resolution: Some("1920x1080".to_string()),
                framerate: None,
                quality: Some("31".to_string()),
                additional_args: vec![],
            },
            EncodingPreset::AudioOnlyMp3 => EncodingProfile {
                name: "Audio Only MP3".to_string(),
                container: "mp3".to_string(),
                video_codec: "none".to_string(),
                audio_codec: "libmp3lame".to_string(),
                video_bitrate: None,
                audio_bitrate: Some("192k".to_string()),
                resolution: None,
                framerate: None,
                quality: Some("2".to_string()),
                additional_args: vec!["-vn".to_string()],
            },
            EncodingPreset::AudioOnlyAac => EncodingProfile {
                name: "Audio Only AAC".to_string(),
                container: "m4a".to_string(),
                video_codec: "none".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: None,
                audio_bitrate: Some("256k".to_string()),
                resolution: None,
                framerate: None,
                quality: Some("2".to_string()),
                additional_args: vec!["-vn".to_string()],
            },
            EncodingPreset::Mp4Adaptive => EncodingProfile {
                name: "MP4 Adaptive".to_string(),
                container: "mp4".to_string(),
                video_codec: "libx264".to_string(),
                audio_codec: "aac".to_string(),
                video_bitrate: None,
                audio_bitrate: Some("192k".to_string()),
                resolution: None, // Keep source resolution
                framerate: None,  // Keep source framerate
                quality: Some("18".to_string()), // High quality CRF
                additional_args: vec![
                    "-preset".to_string(), "medium".to_string(),
                    "-crf".to_string(), "18".to_string(),
                    "-movflags".to_string(), "+faststart".to_string(),
                ],
            },
            EncodingPreset::Custom(profile) => profile.clone(),
        }
    }

    /// Get all available presets
    /// 
    /// Expected to be called by: GUI preset dropdown, CLI help text
    /// Last Change Made: List of all standard presets for UI display
    pub fn all_presets() -> Vec<EncodingPreset> {
        vec![
            EncodingPreset::Mp4_480p,
            EncodingPreset::Mp4_720p,
            EncodingPreset::Mp4_1080p,
            EncodingPreset::Mp4_1440p,
            EncodingPreset::Mp4_4k,
            EncodingPreset::Webm720p,
            EncodingPreset::Webm1080p,
            EncodingPreset::AudioOnlyMp3,
            EncodingPreset::AudioOnlyAac,
            EncodingPreset::Mp4Adaptive,
        ]
    }

    /// Parse preset from string
    /// 
    /// Expected to be called by: CLI argument parsing, configuration loading
    /// Last Change Made: String to preset parsing with error handling
    pub fn from_string(s: &str) -> Result<Self> {
        match s.to_lowercase().as_str() {
            "mp4_480p" => Ok(EncodingPreset::Mp4_480p),
            "mp4_720p" => Ok(EncodingPreset::Mp4_720p),
            "mp4_1080p" => Ok(EncodingPreset::Mp4_1080p),
            "mp4_1440p" => Ok(EncodingPreset::Mp4_1440p),
            "mp4_4k" => Ok(EncodingPreset::Mp4_4k),
            "webm_720p" => Ok(EncodingPreset::Webm720p),
            "webm_1080p" => Ok(EncodingPreset::Webm1080p),
            "audio_mp3" => Ok(EncodingPreset::AudioOnlyMp3),
            "audio_aac" => Ok(EncodingPreset::AudioOnlyAac),
            "mp4_adaptive" => Ok(EncodingPreset::Mp4Adaptive),
            _ => Err(YtDlerError::InvalidEncodingProfile {
                profile: s.to_string(),
            }),
        }
    }
}

impl std::fmt::Display for EncodingPreset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_profile().name)
    }
}

/// Video encoder using FFmpeg
/// 
/// Expected to be used by: Main application for video encoding operations
/// Last Change Made: Complete encoder with FFmpeg integration and hardware acceleration
#[derive(Debug, Clone)]
pub struct Encoder {
    config: Config,
    ffmpeg_path: PathBuf,
}

impl Encoder {
    /// Create a new encoder instance
    /// 
    /// Expected to be called by: Application initialization, YtDler::new()
    /// Last Change Made: Constructor with FFmpeg availability verification
    pub fn new(config: &Config) -> Result<Self> {
        let ffmpeg_path = if let Some(path) = &config.encoding.ffmpeg_path {
            path.clone()
        } else {
            Self::find_ffmpeg()?
        };
        
        Ok(Self {
            config: config.clone(),
            ffmpeg_path,
        })
    }

    /// Find FFmpeg executable
    /// 
    /// Expected to be called by: Constructor, dependency verification
    /// Last Change Made: FFmpeg executable discovery with path resolution
    fn find_ffmpeg() -> Result<PathBuf> {
        let names = ["ffmpeg", "ffmpeg.exe"];
        
        for name in names {
            if let Ok(output) = Command::new(name).arg("-version").output() {
                if output.status.success() {
                    return Ok(PathBuf::from(name));
                }
            }
        }
        
        Err(YtDlerError::FfmpegNotFound)
    }

    /// Encode video file with specified profile
    /// 
    /// Expected to be called by: CLI encode command, GUI encode operation, YtDler::encode_video()
    /// Last Change Made: Updated trait bounds to accept Send + Sync for async compatibility
    pub async fn encode(
        &self,
        input_path: &PathBuf,
        output_path: Option<PathBuf>,
        profile: EncodingProfile,
        mut progress_reporter: Option<Box<dyn ProgressReporter + Send + Sync>>,
    ) -> Result<PathBuf> {
        // Validate input file
        if !input_path.exists() {
            return Err(YtDlerError::FileNotFound {
                path: input_path.display().to_string(),
            });
        }

        // Report initial progress
        if let Some(ref mut reporter) = progress_reporter {
            let info = ProgressInfo::new("Preparing".to_string(), "Analyzing input file".to_string());
            reporter.update(&info);
        }

        // Get input file info
        let input_info = self.get_media_info(input_path).await?;
        
        // Determine output path
        let output_file = output_path.unwrap_or_else(|| {
            let stem = input_path.file_stem().unwrap_or_default();
            let output_name = format!("{}_{}.{}", 
                stem.to_string_lossy(), 
                profile.name.replace(' ', "_").to_lowercase(),
                profile.container
            );
            input_path.parent().unwrap_or(&PathBuf::from(".")).join(output_name)
        });

        // Create output directory
        if let Some(parent) = output_file.parent() {
            std::fs::create_dir_all(parent)?;
        }

        // Check if output file exists
        if output_file.exists() && !self.config.output.overwrite_existing {
            return Err(YtDlerError::FileNotFound {
                path: format!("Output file already exists: {}", output_file.display()),
            });
        }

        // Build FFmpeg command
        let mut cmd = AsyncCommand::new(&self.ffmpeg_path);
        
        // Hardware acceleration (must come before input)
        self.add_hardware_acceleration(&mut cmd);
        
        // Input file
        cmd.args(&["-i", &input_path.display().to_string()]);
        
        // Video codec and settings
        if profile.video_codec != "none" {
            cmd.args(&["-c:v", &profile.video_codec]);
            
            if let Some(bitrate) = &profile.video_bitrate {
                cmd.args(&["-b:v", bitrate]);
            }
            
            if let Some(quality) = &profile.quality {
                if profile.video_codec.contains("x264") || profile.video_codec.contains("x265") {
                    cmd.args(&["-crf", quality]);
                } else if profile.video_codec.contains("vp9") {
                    cmd.args(&["-crf", quality]);
                }
            }
            
            if let Some(resolution) = &profile.resolution {
                cmd.args(&["-s", resolution]);
            }
            
            if let Some(framerate) = &profile.framerate {
                cmd.args(&["-r", framerate]);
            }
        }
        
        // Audio codec and settings
        if profile.audio_codec != "none" {
            cmd.args(&["-c:a", &profile.audio_codec]);
            
            if let Some(bitrate) = &profile.audio_bitrate {
                cmd.args(&["-b:a", bitrate]);
            }
        }
        
        // Threading
        if self.config.encoding.encoding_threads > 0 {
            cmd.args(&["-threads", &self.config.encoding.encoding_threads.to_string()]);
        }
        
        // Additional arguments
        for arg in &profile.additional_args {
            cmd.arg(arg);
        }
        
        for arg in &self.config.encoding.ffmpeg_args {
            cmd.arg(arg);
        }
        
        // Progress tracking
        cmd.args(&["-progress", "pipe:1"]);
        
        // Overwrite output
        cmd.arg("-y");
        
        // Output file
        cmd.arg(&output_file);
        
        // Set up process
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        
        // Report encoding start
        if let Some(ref mut reporter) = progress_reporter {
            let mut info = ProgressInfo::new("Encoding".to_string(), "Starting encoding".to_string());
            info.total_bytes = input_info.size;
            reporter.update(&info);
        }
        
        // Execute encoding
        let mut child = cmd.spawn()
            .map_err(|e| YtDlerError::ProcessFailed {
                command: "ffmpeg".to_string(),
                error: e.to_string(),
            })?;
        
        // Monitor progress
        let mut error_lines = Vec::new();
        
        // Read progress from stdout
        if let Some(stdout) = child.stdout.take() {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();
            
            while let Some(line) = lines.next_line().await? {
                // Parse progress from FFmpeg output
                if let Some(ref mut reporter) = progress_reporter {
                    if let Some(progress_info) = parse_ffmpeg_progress(&line, &input_info) {
                        let mut info = ProgressInfo::new("Encoding".to_string(), progress_info.message);
                        info.progress = progress_info.progress;
                        reporter.update(&info);
                    }
                    
                    // Check for cancellation
                    if reporter.is_cancelled() {
                        let _ = child.kill().await;
                        return Err(YtDlerError::Cancelled);
                    }
                }
            }
        }
        
        // Read stderr for errors
        if let Some(stderr) = child.stderr.take() {
            use tokio::io::{AsyncBufReadExt, BufReader};
            let reader = BufReader::new(stderr);
            let mut lines = reader.lines();
            
            while let Some(line) = lines.next_line().await? {
                error_lines.push(line);
            }
        }
        
        // Wait for completion
        let status = child.wait().await
            .map_err(|e| YtDlerError::ProcessFailed {
                command: "ffmpeg".to_string(),
                error: e.to_string(),
            })?;
        
        if !status.success() {
            if let Some(ref mut reporter) = progress_reporter {
                reporter.error("Encoding failed".to_string());
            }
            
            return Err(YtDlerError::EncodingFailed {
                reason: error_lines.join("\n"),
            });
        }
        
        if let Some(ref mut reporter) = progress_reporter {
            reporter.complete(format!("Encoded: {}", output_file.display()));
        }
        
        Ok(output_file)
    }

    /// Add hardware acceleration arguments to FFmpeg command
    /// 
    /// Expected to be called by: encode() during command construction
    /// Last Change Made: Hardware acceleration setup with auto-detection
    fn add_hardware_acceleration(&self, cmd: &mut AsyncCommand) {
        match self.config.encoding.hardware_acceleration.as_str() {
            "nvidia" | "nvenc" => {
                cmd.args(&["-hwaccel", "cuda"]);
            }
            "amd" | "vaapi" => {
                cmd.args(&["-hwaccel", "vaapi"]);
            }
            "intel" | "qsv" => {
                cmd.args(&["-hwaccel", "qsv"]);
            }
            "auto" => {
                // Try to detect available hardware acceleration
                if self.is_hardware_accel_available("cuda") {
                    cmd.args(&["-hwaccel", "cuda"]);
                } else if self.is_hardware_accel_available("vaapi") {
                    cmd.args(&["-hwaccel", "vaapi"]);
                } else if self.is_hardware_accel_available("qsv") {
                    cmd.args(&["-hwaccel", "qsv"]);
                }
            }
            _ => {
                // No hardware acceleration
            }
        }
    }

    /// Check if hardware acceleration is available
    /// 
    /// Expected to be called by: add_hardware_acceleration() for auto-detection
    /// Last Change Made: Hardware acceleration availability detection
    fn is_hardware_accel_available(&self, accel: &str) -> bool {
        let output = Command::new(&self.ffmpeg_path)
            .args(&["-hwaccels"])
            .output();
        
        if let Ok(output) = output {
            let stdout = String::from_utf8_lossy(&output.stdout);
            stdout.contains(accel)
        } else {
            false
        }
    }

    /// Get media file information
    /// 
    /// Expected to be called by: encode() for input analysis
    /// Last Change Made: Media file analysis using FFprobe
    async fn get_media_info(&self, input_path: &PathBuf) -> Result<MediaInfo> {
        // Try to find ffprobe
        let ffprobe_path = self.find_ffprobe().unwrap_or_else(|_| PathBuf::from("ffprobe"));
        
        let mut cmd = AsyncCommand::new(&ffprobe_path);
        cmd.args(&[
            "-v", "quiet",
            "-print_format", "json",
            "-show_format",
            "-show_streams",
            &input_path.display().to_string(),
        ]);
        
        let output = cmd.output().await
            .map_err(|e| YtDlerError::ProcessFailed {
                command: "ffprobe".to_string(),
                error: e.to_string(),
            })?;
        
        if !output.status.success() {
            return Err(YtDlerError::Internal {
                message: "Failed to analyze input file".to_string(),
            });
        }
        
        let json_str = String::from_utf8_lossy(&output.stdout);
        let probe_data: serde_json::Value = serde_json::from_str(&json_str)?;
        
        let duration = probe_data["format"]["duration"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok());
        
        let size = probe_data["format"]["size"]
            .as_str()
            .and_then(|s| s.parse::<u64>().ok());
        
        Ok(MediaInfo {
            duration,
            size,
        })
    }

    /// Find FFprobe executable
    /// 
    /// Expected to be called by: get_media_info() for media analysis
    /// Last Change Made: FFprobe executable discovery
    fn find_ffprobe(&self) -> Result<PathBuf> {
        let names = ["ffprobe", "ffprobe.exe"];
        
        for name in names {
            if let Ok(output) = Command::new(name).arg("-version").output() {
                if output.status.success() {
                    return Ok(PathBuf::from(name));
                }
            }
        }
        
        Err(YtDlerError::Internal {
            message: "FFprobe not found".to_string(),
        })
    }
}

/// Media file information
/// 
/// Expected to be used by: Progress calculation, encoding planning
/// Last Change Made: Media metadata structure for encoding operations
#[derive(Debug)]
struct MediaInfo {
    duration: Option<f64>,
    size: Option<u64>,
}

/// Progress information parsed from FFmpeg output
/// 
/// Expected to be used by: Progress parsing during encoding
/// Last Change Made: Progress structure for FFmpeg output parsing
#[derive(Debug)]
struct FfmpegProgress {
    progress: f64,
    message: String,
}

/// Parse progress information from FFmpeg output line
/// 
/// Expected to be called by: encode() during progress monitoring
/// Last Change Made: FFmpeg progress line parsing with time-based calculation
fn parse_ffmpeg_progress(line: &str, media_info: &MediaInfo) -> Option<FfmpegProgress> {
    if line.starts_with("out_time_ms=") {
        let time_str = line.strip_prefix("out_time_ms=")?;
        let time_ms = time_str.trim().parse::<u64>().ok()?;
        let time_seconds = time_ms as f64 / 1_000_000.0;
        
        if let Some(duration) = media_info.duration {
            let progress = (time_seconds / duration).clamp(0.0, 1.0);
            return Some(FfmpegProgress {
                progress,
                message: format!("Encoding... {:.1}%", progress * 100.0),
            });
        }
    }
    
    None
}

// finished code
