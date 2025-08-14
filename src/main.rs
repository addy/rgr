use anyhow::{Context, Result};
use clap::{Arg, Command};
use colored::*;
use dialoguer::Confirm;
use reqwest::Client;
use serde::Deserialize;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::{Command as StdCommand, Stdio};
use std::str;

#[derive(Deserialize, Debug)]
struct QuantumResponse {
    data: Vec<u8>,
    success: bool,
}

struct GitRoulette {
    api_key: String,
    api_url: String,
    client: Client,
}

impl GitRoulette {
    fn new(api_key: String) -> Self {
        Self {
            api_key,
            api_url: "https://api.quantumnumbers.anu.edu.au".to_string(),
            client: Client::new(),
        }
    }

    async fn get_quantum_random(&self, max_value: usize) -> Result<usize> {
        let url = format!("{}?length=1&type=uint8", self.api_url);
        
        let response = self
            .client
            .get(&url)
            .header("x-api-key", &self.api_key)
            .send()
            .await
            .context("Failed to make request to quantum API")?;

        if !response.status().is_success() {
            anyhow::bail!("Quantum API request failed with status: {}", response.status());
        }

        let quantum_response: QuantumResponse = response
            .json()
            .await
            .context("Failed to parse quantum API response")?;

        if !quantum_response.success || quantum_response.data.is_empty() {
            anyhow::bail!("Quantum API returned unsuccessful response");
        }

        // Convert the quantum random byte to our desired range
        let random_byte = quantum_response.data[0] as usize;
        Ok(random_byte % max_value)
    }

    fn get_git_commands(&self) -> Result<Vec<String>> {
        let output = StdCommand::new("git")
            .arg("help")
            .arg("-a")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .context("Failed to execute 'git help -a'")?;

        if !output.status.success() {
            anyhow::bail!("Git help command failed");
        }

        let stdout = str::from_utf8(&output.stdout)?;
        let mut commands = Vec::new();
        let mut in_main_commands = false;
        let mut in_command_section = false;

        for line in stdout.lines() {
            if line.contains("Main Porcelain Commands") {
                in_main_commands = true;
                continue;
            }
            
            if line.contains("Ancillary Commands") || line.contains("Low-level Commands") {
                in_command_section = true;
                in_main_commands = false;
                continue;
            }

            if in_main_commands || in_command_section {
                if line.trim().is_empty() {
                    continue;
                }
                
                // Extract command names (they're usually indented and followed by description)
                let trimmed = line.trim();
                if !trimmed.is_empty() && !trimmed.starts_with(' ') && !trimmed.contains(':') {
                    // This might be a section header, skip
                    continue;
                }
                
                if let Some(first_word) = trimmed.split_whitespace().next() {
                    if !first_word.is_empty() && first_word.chars().all(|c| c.is_alphanumeric() || c == '-') {
                        commands.push(first_word.to_string());
                    }
                }
            }
        }

        // Add some common commands that might not show up in help
        let additional_commands = vec![
            "add", "commit", "push", "pull", "clone", "status", "log", "diff",
            "branch", "checkout", "merge", "rebase", "reset", "tag", "stash",
            "remote", "fetch", "init", "config", "blame", "show", "grep",
        ];

        for cmd in additional_commands {
            if !commands.contains(&cmd.to_string()) {
                commands.push(cmd.to_string());
            }
        }

        // Remove duplicates and sort
        commands.sort();
        commands.dedup();

        Ok(commands)
    }

    fn is_dangerous_command(&self, command: &str) -> bool {
        let dangerous = vec![
            "reset", "clean", "rebase", "filter-branch", "reflog",
            "gc", "prune", "fsck", "repack", "commit-graph",
            "multi-pack-index", "pack-objects", "unpack-objects",
            "update-ref", "symbolic-ref", "update-index", "read-tree",
            "write-tree", "commit-tree", "mktag", "mktree",
        ];
        dangerous.contains(&command)
    }

    async fn execute_random_git_command(&self, dry_run: bool, force: bool) -> Result<()> {
        println!("{}", "🎰 Welcome to Russian Git Roulette! 🎰".red().bold());
        println!("{}", "Using quantum randomness to select your fate...".yellow());

        let commands = self.get_git_commands()
            .context("Failed to get git commands")?;

        if commands.is_empty() {
            anyhow::bail!("No git commands found!");
        }

        println!("Found {} git commands", commands.len());

        let random_index = self.get_quantum_random(commands.len()).await
            .context("Failed to get quantum random number")?;

        let selected_command = &commands[random_index];

        println!("\n{} {}", "🎲 Quantum dice rolled:".cyan().bold(), random_index);
        println!("{} {}", "🎯 Selected command:".green().bold(), selected_command.yellow().bold());

        if self.is_dangerous_command(selected_command) {
            println!("{}", "⚠️  WARNING: This command is potentially dangerous!".red().bold());
        }

        if dry_run {
            println!("{}", "\n🏃 DRY RUN MODE - Command not executed".blue().bold());
            println!("Would execute: git {}", selected_command);
            return Ok(());
        }

        if !force {
            if !Confirm::new()
                .with_prompt(format!("Execute 'git {}'?", selected_command))
                .default(false)
                .interact()?
            {
                println!("{}", "💔 You chose to live another day...".yellow());
                return Ok(());
            }
        }

        println!("\n{}", "🚀 Executing command...".green().bold());
        
        let mut cmd = StdCommand::new("git");
        cmd.arg(selected_command);

        // Add some safe default arguments for dangerous commands
        match selected_command.as_str() {
            "reset" => {
                cmd.arg("--soft");
                cmd.arg("HEAD~0"); // Essentially a no-op
                println!("Added safety arguments: --soft HEAD~0");
            }
            "clean" => {
                cmd.arg("-n"); // Dry run by default
                println!("Added safety argument: -n (dry run)");
            }
            _ => {}
        }

        let output = cmd
            .output()
            .context("Failed to execute git command")?;

        println!("\n{}", "📤 Command output:".cyan().bold());
        if !output.stdout.is_empty() {
            println!("{}", str::from_utf8(&output.stdout)?);
        }
        if !output.stderr.is_empty() {
            println!("{}", str::from_utf8(&output.stderr)?.red());
        }

        if output.status.success() {
            println!("{}", "✅ Command executed successfully!".green().bold());
        } else {
            println!("{}", "❌ Command failed!".red().bold());
        }

        Ok(())
    }
}

fn resolve_api_key(cli_key: Option<&String>) -> Result<String> {
    // Priority order:
    // 1. CLI argument
    // 2. Environment variable RGR_API_KEY
    // 3. Config file ~/.rgr_config
    
    if let Some(key) = cli_key {
        return Ok(key.clone());
    }
    
    // Try environment variable
    if let Ok(key) = env::var("RGR_API_KEY") {
        if !key.trim().is_empty() {
            println!("{}", "📝 Using API key from RGR_API_KEY environment variable".blue());
            return Ok(key);
        }
    }
    
    // Try config file
    if let Ok(home) = env::var("HOME") {
        let config_path = PathBuf::from(home).join(".rgr_config");
        if config_path.exists() {
            if let Ok(config_content) = fs::read_to_string(&config_path) {
                for line in config_content.lines() {
                    let line = line.trim();
                    if line.starts_with("RGR_API_KEY=") {
                        let key = line.split('=').nth(1).unwrap_or("").trim_matches('"');
                        if !key.is_empty() {
                            println!("{}", "📝 Using API key from ~/.rgr_config".blue());
                            return Ok(key.to_string());
                        }
                    }
                    if line.starts_with("export RGR_API_KEY=") {
                        let key = line.split('=').nth(1).unwrap_or("").trim_matches('"');
                        if !key.is_empty() {
                            println!("{}", "📝 Using API key from ~/.rgr_config".blue());
                            return Ok(key.to_string());
                        }
                    }
                }
            }
        }
    }
    
    anyhow::bail!(
        "No API key provided! Use one of:\n\
         1. CLI flag: --api-key YOUR_KEY\n\
         2. Environment variable: export RGR_API_KEY=YOUR_KEY\n\
         3. Config file: echo 'RGR_API_KEY=YOUR_KEY' > ~/.rgr_config\n\
         \n\
         Get your API key from: https://quantumnumbers.anu.edu.au/"
    );
}

#[tokio::main]
async fn main() -> Result<()> {
    let matches = Command::new("rgr")
        .version("0.1.0")
        .about("Russian Git Roulette - Execute random git commands using quantum RNG")
        .long_about("🎰 Russian Git Roulette 🎰\n\nUses quantum randomness from ANU to select and execute random git commands.\nBe careful - this can be dangerous! Always use --dry-run first.")
        .arg(
            Arg::new("api-key")
                .long("api-key")
                .short('k')
                .value_name("KEY")
                .help("Quantum API key from ANU (can also use RGR_API_KEY env var or ~/.rgr_config)")
        )
        .arg(
            Arg::new("dry-run")
                .long("dry-run")
                .short('d')
                .help("Show what command would be executed without running it")
                .action(clap::ArgAction::SetTrue)
        )
        .arg(
            Arg::new("force")
                .long("force")
                .short('f')
                .help("Execute without confirmation prompt")
                .action(clap::ArgAction::SetTrue)
        )
        .get_matches();

    let api_key = resolve_api_key(matches.get_one::<String>("api-key"))?;
    let dry_run = matches.get_flag("dry-run");
    let force = matches.get_flag("force");

    let roulette = GitRoulette::new(api_key);
    
    roulette.execute_random_git_command(dry_run, force).await?;

    Ok(())
}
