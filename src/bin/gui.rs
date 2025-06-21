use env_logger::Env;
use log::{error, info};
use yt_dler::gui;
use yt_dler::utils::check_dependencies;

/// GUI Application Entry Point
/// 
/// Expected to be called by: GUI binary execution
/// Last Change Made: GUI application launcher with dependency checks
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logging for GUI (less verbose by default)
    env_logger::Builder::from_env(Env::default().default_filter_or("warn")).init();

    info!("Starting YouTube Downloader & Encoder GUI");

    // Check dependencies before starting GUI
    match check_dependencies() {
        Ok(status) => {
            if !status.all_available() {
                let missing = status.missing_dependencies();
                let missing_list = missing.join(", ");
                error!("Missing dependencies: {}", missing_list);
                
                // Try to show native error dialog if possible
                #[cfg(feature = "native-dialog")]
                {
                    use native_dialog::{MessageDialog, MessageType};
                    let _ = MessageDialog::new()
                        .set_type(MessageType::Error)
                        .set_title("Missing Dependencies")
                        .set_text(&format!(
                            "The following dependencies are missing:\n\n{}\n\nPlease install them and try again.\n\nFor installation instructions, run:\nyt-dler-cli --check-deps",
                            missing_list
                        ))
                        .show_alert();
                }
                
                // Fallback to console error
                eprintln!("❌ Missing dependencies: {}", missing_list);
                eprintln!("💡 Run 'yt-dler-cli --check-deps' for installation instructions");
                
                return Err("Missing dependencies".into());
            }
        }
        Err(e) => {
            error!("Error checking dependencies: {}", e);
            return Err(Box::new(e));
        }
    }

    info!("Dependencies check passed, launching GUI");

    // Launch the GUI application
    match gui::run() {
        Ok(()) => {
            info!("GUI application exited normally");
            Ok(())
        }
        Err(e) => {
            error!("GUI application error: {}", e);
            Err(e)
        }
    }
}
