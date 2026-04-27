use autotrader::{
    ig_api::rest_api::IGRestClient, live_setup::live_setup, utilities::date_time_to_string,
};
use chrono::Utc;
use fern::colors::{Color, ColoredLevelConfig};
use std::path::Path;

// TODO: Send fills/confirms to TradingApplication from outside both for bt and live
// TODO: Use async reqwest client. Need to move most things to async
// TODO: Position creation on live
// TODO: Working order creation on live
// TODO: Working order creation on bt
// TODO: Autologin for rest client (and streaming client?)

#[tokio::main]
async fn main() -> Result<(), anyhow::Error> {
    setup_logging::<&'static str>(
        log::LevelFilter::Debug,
        log::LevelFilter::Trace,
        // Some("output.log"),
        None,
    )?;

    live_setup().await.unwrap();

    Ok(())
}

fn setup_logging<P: AsRef<Path>>(
    stdout_level: log::LevelFilter,
    file_level: log::LevelFilter,
    output_file: Option<P>,
) -> Result<(), anyhow::Error> {
    // Configure colors for all log levels
    let colors_line = ColoredLevelConfig::new()
        .error(Color::TrueColor {
            r: 232,
            g: 81,
            b: 85,
        })
        .warn(Color::TrueColor {
            r: 230,
            g: 209,
            b: 119,
        })
        .info(Color::TrueColor {
            r: 172,
            g: 212,
            b: 180,
        })
        .debug(Color::TrueColor {
            r: 165,
            g: 196,
            b: 209,
        })
        .trace(Color::TrueColor {
            r: 180,
            g: 180,
            b: 180,
        });

    let stdout_config = fern::Dispatch::new()
        .format(move |out, message, record| {
            out.finish(format_args!(
                "{color_line}{level} [{target}] {message}\x1B[0m",
                color_line = format_args!(
                    "\x1B[{}m",
                    colors_line.get_color(&record.level()).to_fg_str()
                ),
                level = record.level(),
                target = record.target(),
                message = message,
            ))
        })
        .level(stdout_level)
        .chain(std::io::stdout());

    if let Some(output_file) = output_file {
        let file_config = fern::Dispatch::new()
            .format(|out, message, record| {
                out.finish(format_args!(
                    "{date_time} {level} [{target}] {message}",
                    date_time = date_time_to_string(&Utc::now()),
                    level = record.level(),
                    target = record.target(),
                    message = message
                ))
            })
            .level(file_level)
            .chain(fern::log_file(output_file)?);

        fern::Dispatch::new()
            .chain(file_config)
            .chain(stdout_config)
            .apply()?;
    } else {
        fern::Dispatch::new().chain(stdout_config).apply()?;
    }

    Ok(())
}
