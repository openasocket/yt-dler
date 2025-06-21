use clap::{Arg, Command};
use env_logger::Env;
use log::{debug, error, info, warn};
use std::path::PathBuf;
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use tokio::signal;
use yt_dler::{
    config::Config,
    downloader::VideoQuality,
    encoder::EncodingPreset,
    progress::CliProgressReporter,
    utils::check_dependencies,
    YtDler,
};

/// CLI Application
/// 
/// Expected to be called by: Command line interface
/// Last Change Made: CLI entry point with argument parsing and operation handling
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging
    env_logger::Builder::from_env(Env::default().default_filter_or("info")).init();

    // Parse command line arguments
    let matches = Command::new("yt-dler-cli")
        .version("1.0.0")
        .author("YouTube Downloader & Encoder")
        .about("Download and encode YouTube videos from the command line")
        .arg(
            Arg::new("url")
                .help("YouTube video URL to download")
                .required(false)
                .index(1),
        )
        .arg(
            Arg::new("output")
                .short('o')
                .long("output")
                .value_name("DIR")
                .help("Output directory for downloaded files")
                .default_value("YouTube Downloads"),
        )
        .arg(
            Arg::new("quality")
                .short('q')
                .long("quality")
                .value_name("QUALITY")
                .help("Video quality to download")
                .default_value("best")
                .value_parser(["best", "worst", "720p", "1080p", "1440p", "2160p"]),
        )
        .arg(
            Arg::new("preset")
                .short('p')
                .long("preset")
                .value_name("PRESET")
                .help("Encoding preset to use")
                .default_value("mp4_adaptive")
                .value_parser([
                    "mp4_480p", "mp4_720p", "mp4_1080p", "mp4_1440p", "mp4_4k",
                    "webm_720p", "webm_1080p", "audio_mp3", "audio_aac", "mp4_adaptive"
                ]),
        )
        .arg(
            Arg::new("download-only")
                .short('d')
                .long("download-only")
                .help("Download only, skip encoding")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            Arg::new("config")
                .short('c')
                .long("config")
                .value_name("FILE")
                .help("Custom configuration file path"),
        )
        .arg(
            Arg::new("verbose")
                .short('v')
                .long("verbose")
                .help("Enable verbose output")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            Arg::new("quiet")
                .long("quiet")
                .help("Suppress progress output")
                .action(clap::ArgAction::SetTrue),
        )
        .arg(
            Arg::new("check-deps")
                .long("check-deps")
                .help("Check for required dependencies and exit")
                .action(clap::ArgAction::SetTrue),
        )
        .get_matches();

    // Handle dependency check
    if matches.get_flag("check-deps") {
        return handle_dependency_check().await;
    }

    // Ensure URL is provided when not checking dependencies
    let url = matches.get_one::<String>("url")
        .ok_or("URL is required when not using --check-deps")?;

    // Set up cancellation handler
    let cancelled = Arc::new(AtomicBool::new(false));
    let cancelled_clone = cancelled.clone();
    
    tokio::spawn(async move {
        signal::ctrl_c().await.expect("Failed to listen for Ctrl+C");
        cancelled_clone.store(true, Ordering::Relaxed);
        warn!("Received Ctrl+C, cancelling operation...");
    });

    // Extract arguments
    let output_dir = PathBuf::from(matches.get_one::<String>("output").unwrap());
    let _quality = matches.get_one::<String>("quality").unwrap();
    let preset_str = matches.get_one::<String>("preset").unwrap();
    let download_only = matches.get_flag("download-only");
    let _verbose = matches.get_flag("verbose");
    let quiet = matches.get_flag("quiet");

    // Load config (CLI args override config file settings)
    let mut config = if let Some(_config_path) = matches.get_one::<String>("config") {
        // For now, just load default config when path is specified
        // TODO: Implement load_from_path method
        Config::load_or_default()?
    } else {
        Config::load_or_default()?
    };

    // Override config with CLI arguments
    if let Some(quality) = matches.get_one::<String>("quality") {
        config.download.preferred_quality = quality.clone();
    }

    if let Some(output) = matches.get_one::<String>("output") {
        config.output.output_directory = PathBuf::from(output);
    }

    // Check system dependencies
    match yt_dler::utils::check_dependencies() {
        Ok(status) => {
            if !status.all_available() {
                let missing = status.missing_dependencies();
                error!("Missing dependencies: {}", missing.join(", "));
                
                for instruction in status.installation_instructions() {
                    println!("  {}", instruction);
                }
                
                return Ok(());
            }
            debug!("All dependencies found");
        }
        Err(e) => {
            error!("Dependency check failed: {}", e);
            return Err(e.into());
        }
    }

    // Parse encoding preset
    let preset = if download_only {
        EncodingPreset::Mp4_720p // Default, won't be used
    } else {
        EncodingPreset::from_string(preset_str).map_err(|e| {
            format!("Invalid encoding preset '{}': {}", preset_str, e)
        })?
    };

    // Parse quality argument
    let quality = if let Some(quality_str) = matches.get_one::<String>("quality") {
        match quality_str.as_str() {
            "best" => Some(VideoQuality::Best),
            "worst" => Some(VideoQuality::Worst),
            "audio" => Some(VideoQuality::Audio),
            _ => {
                // Try to parse as height (e.g., "720p", "1080p", "2160p")
                if let Some(height_str) = quality_str.strip_suffix('p') {
                    if let Ok(height) = height_str.parse::<u32>() {
                        Some(VideoQuality::Height(height))
                    } else {
                        Some(VideoQuality::Custom(quality_str.clone()))
                    }
                } else if let Ok(height) = quality_str.parse::<u32>() {
                    Some(VideoQuality::Height(height))
                } else {
                    Some(VideoQuality::Custom(quality_str.clone()))
                }
            }
        }
    } else {
        Some(VideoQuality::Best) // Default to best quality
    };

    // Create YtDler instance
    let yt_dler = YtDler::new().await?;

    // Perform operation
    let result = if download_only {
        info!("Starting download: {} with quality: {:?}", url, quality);
        let progress_reporter = CliProgressReporter::new(None);
        yt_dler.download_video(url, &output_dir, quality, Some(Box::new(progress_reporter))).await
    } else {
        info!("Starting download and encode: {} -> {:?} with quality: {:?}", url, preset, quality);
        let progress_reporter_download = CliProgressReporter::new(None);
        let progress_reporter_encode = CliProgressReporter::new(None);
        yt_dler.download_and_encode(url, &output_dir, quality, Some(preset), Some(Box::new(progress_reporter_download)), Some(Box::new(progress_reporter_encode))).await
    };

    // Handle result
    match result {
        Ok(output_path) => {
            info!("✓ Success: {}", output_path.display());
            println!("Downloaded to: {}", output_path.display());
        }
        Err(e) => {
            error!("❌ Operation failed: {}", e);
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    }

    Ok(())
}

/// Handle dependency check command
/// 
/// Expected to be called by: --check-deps flag
/// Last Change Made: Dependency validation and reporting
async fn handle_dependency_check() -> Result<(), Box<dyn std::error::Error>> {
    println!("🔍 Checking dependencies...");
    
    match check_dependencies() {
        Ok(status) => {
            if status.all_available() {
                println!("✅ All dependencies found!");
                println!("\nDependency Status:");
                println!("  yt-dlp: {}", if status.ytdlp { "✅" } else { "❌" });
                println!("  ffmpeg: {}", if status.ffmpeg { "✅" } else { "❌" });
                println!("  ffprobe: {}", if status.ffprobe { "✅" } else { "❌" });
            } else {
                println!("❌ Missing dependencies:");
                let missing = status.missing_dependencies();
                for dep in &missing {
                    println!("  • {}", dep);
                }
                
                println!("\n💡 Installation suggestions:");
                for instruction in status.installation_instructions() {
                    println!("  {}", instruction);
                }
                
                return Err("Missing dependencies".into());
            }
        }
        Err(e) => {
            println!("❌ Failed to check dependencies: {}", e);
            return Err(e.into());
        }
    }
    
    Ok(())
}

/// Get user-friendly error suggestions
/// 
/// Expected to be called by: Error handling, user guidance
/// Last Change Made: Error analysis and suggestion generation
fn get_error_suggestion(error: &yt_dler::error::YtDlerError) -> Option<String> {
    use yt_dler::error::YtDlerError;
    
    match error {
        YtDlerError::Network(_) => {
            Some("Check your internet connection and try again".to_string())
        }
        YtDlerError::InvalidYouTubeUrl { .. } => {
            Some("Ensure the URL is a valid YouTube video URL".to_string())
        }
        YtDlerError::ProcessFailed { command, .. } => {
            if command.contains("yt-dlp") {
                Some("Make sure yt-dlp is installed and up to date: pip install --upgrade yt-dlp".to_string())
            } else if command.contains("ffmpeg") {
                Some("Make sure FFmpeg is installed and available in your PATH".to_string())
            } else {
                None
            }
        }
        YtDlerError::DiskFull => {
            Some("Free up disk space and try again".to_string())
        }
        YtDlerError::Cancelled => {
            Some("Operation was cancelled by user request".to_string())
        }
        _ => None,
    }
}

/// Display help information
/// 
/// Expected to be called by: Help command, usage examples
/// Last Change Made: Help text and usage examples
#[allow(dead_code)]
fn print_usage_examples() {
    println!("📚 Usage Examples:");
    println!();
    println!("  # Download video in best quality:");
    println!("  yt-dler-cli 'https://youtube.com/watch?v=...'");
    println!();
    println!("  # Download and encode to 720p MP4:");
    println!("  yt-dler-cli 'https://youtube.com/watch?v=...' --preset mp4_720p");
    println!();
    println!("  # Download only (no encoding):");
    println!("  yt-dler-cli 'https://youtube.com/watch?v=...' --download-only");
    println!();
    println!("  # Custom output directory:");
    println!("  yt-dler-cli 'https://youtube.com/watch?v=...' --output /path/to/downloads");
    println!();
    println!("  # Extract audio only:");
    println!("  yt-dler-cli 'https://youtube.com/watch?v=...' --preset audio_mp3");
    println!();
    println!("  # Quiet mode (no progress):");
    println!("  yt-dler-cli 'https://youtube.com/watch?v=...' --quiet");
    println!();
    println!("  # Check dependencies:");
    println!("  yt-dler-cli --check-deps");
    println!();
}
