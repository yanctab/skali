//! The program behind `just tiles`: it has the tiles of a variant and no
//! panel config built in. It lists the tiles and cannot serve. The config,
//! if there is one, is named on the command line and read at run time.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde::Serialize;
use skali_module_api::{Module, Visibility};

use crate::{panel_config, validate, PanelLayout};

#[derive(Parser)]
#[command(name = "skali-list", about = "The tiles of a skali build")]
struct Cli {
    #[command(subcommand)]
    command: ListCommand,
}

#[derive(Subcommand)]
enum ListCommand {
    /// Print every tile of the build, and whether the panel config lists it
    Tiles {
        /// Machine-readable output
        #[arg(long)]
        json: bool,
        /// The panel config of the variant
        #[arg(long, required_unless_present = "missing")]
        panel: Option<PathBuf>,
        /// There is no panel config, and this says where it was looked for
        #[arg(long, conflicts_with = "panel")]
        missing: Option<String>,
    },
    /// Print a first panel config: every tile, in declaration order
    PanelConfig,
}

#[derive(Serialize)]
struct Listing<'a> {
    variant: &'a str,
    panel_config: ConfigState,
    tiles: Vec<ListedTile<'a>>,
}

#[derive(Serialize)]
struct ConfigState {
    state: State,
    file: Option<PathBuf>,
    /// What is wrong with a config that is not `ok`.
    problems: Vec<String>,
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum State {
    Ok,
    Missing,
    Invalid,
}

#[derive(Serialize)]
struct ListedTile<'a> {
    id: &'a str,
    module: &'a str,
    title: &'a str,
    description: &'a str,
    /// As the tile declares it; a panel config may say otherwise.
    visibility: Visibility,
    /// Only known with a config that fits the build.
    #[serde(skip_serializing_if = "Option::is_none")]
    on_panel: Option<bool>,
}

/// Runs the listing program of one variant with its tiles.
///
/// A missing or invalid panel config is not a failure here: the list is
/// what someone needs to write or repair one, and it says what is wrong.
/// `just build` is what stops on such a config.
pub fn list(variant: &str, modules: Vec<Module>) -> ExitCode {
    let cli = Cli::parse();
    let problems = validate(&modules);
    if !problems.is_empty() {
        for problem in &problems {
            eprintln!("invalid tile set: {problem}");
        }
        return ExitCode::from(2);
    }
    match cli.command {
        ListCommand::Tiles {
            json,
            panel,
            missing,
        } => {
            let listing = listing(variant, &modules, panel, missing);
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&listing).expect("the listing serializes")
                );
            } else {
                print!("{}", as_text(&listing));
            }
        }
        ListCommand::PanelConfig => print!("{}", first_config(&modules)),
    }
    ExitCode::SUCCESS
}

fn listing<'a>(
    variant: &'a str,
    modules: &'a [Module],
    file: Option<PathBuf>,
    missing: Option<String>,
) -> Listing<'a> {
    let (state, layout, problems) = match &file {
        None => (State::Missing, None, missing.into_iter().collect()),
        Some(file) => match read(file, modules) {
            Ok(layout) => (State::Ok, Some(layout), Vec::new()),
            Err(problems) => (State::Invalid, None, problems),
        },
    };
    let tiles = modules
        .iter()
        .flat_map(|module| module.tiles.iter().map(move |tile| (module, tile)))
        .map(|(module, tile)| ListedTile {
            id: &tile.id,
            module: &module.id,
            title: &tile.title,
            description: &tile.description,
            visibility: tile.visibility,
            on_panel: layout.as_ref().map(|layout| layout.lists(&tile.id)),
        })
        .collect();
    Listing {
        variant,
        panel_config: ConfigState {
            state,
            file,
            problems,
        },
        tiles,
    }
}

/// Only what a config needs: each tile's visibility stays the one it
/// declares. Written by hand to give one line per tile.
fn first_config(modules: &[Module]) -> String {
    let tiles: Vec<String> = modules
        .iter()
        .flat_map(|module| &module.tiles)
        .map(|tile| format!("    {{ \"id\": {} }}", serde_json::json!(tile.id)))
        .collect();
    let tiles = if tiles.is_empty() {
        "[]".to_string()
    } else {
        format!("[\n{}\n  ]", tiles.join(",\n"))
    };
    format!("{{\n  \"name\": \"My panel\",\n  \"tiles\": {tiles}\n}}\n")
}

/// The config as a build of these tiles would take it.
fn read(file: &PathBuf, modules: &[Module]) -> Result<PanelLayout, Vec<String>> {
    let json = std::fs::read(file).map_err(|error| vec![error.to_string()])?;
    let tile_ids: Vec<&str> = modules
        .iter()
        .flat_map(|module| &module.tiles)
        .map(|tile| tile.id.as_str())
        .collect();
    panel_config::parse(&json, &tile_ids)
}

fn as_text(listing: &Listing) -> String {
    let config = &listing.panel_config;
    let file = config.file.as_ref().map(|file| file.display().to_string());
    let file = file.unwrap_or_default();
    let mut out = format!("tiles of variant {}\n", listing.variant);
    out.push_str(&match config.state {
        State::Ok => format!("panel config: {file}\n"),
        State::Missing => "panel config: missing\n".to_string(),
        State::Invalid => format!("panel config: invalid, {file}\n"),
    });
    for problem in &config.problems {
        out.push_str(&format!("  {problem}\n"));
    }
    if listing.tiles.is_empty() {
        out.push_str("\nno tiles in this build\n");
    }
    for tile in &listing.tiles {
        let visibility = match tile.visibility {
            Visibility::Locked => "locked",
            Visibility::Hidden => "hidden",
        };
        out.push_str(&format!(
            "\n{}\n  title         {}\n  description   {}\n  visibility    {visibility}\n",
            tile.id, tile.title, tile.description
        ));
        if let Some(on_panel) = tile.on_panel {
            let on_panel = if on_panel { "yes" } else { "no" };
            out.push_str(&format!("  on the panel  {on_panel}\n"));
        }
    }
    out
}
