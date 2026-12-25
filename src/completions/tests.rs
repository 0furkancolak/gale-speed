use std::collections::BTreeSet;

use super::*;
use crate::cli::USAGE;

/// All long options that a text mentions.
fn options_in(text: &str) -> BTreeSet<&str> {
    text.split(|character: char| !character.is_ascii_alphanumeric() && character != '-')
        .filter(|word| word.starts_with("--") && word.len() > 2)
        .collect()
}

#[test]
fn completions_know_exactly_the_options_of_the_help() {
    let known: Vec<&str> = COMMANDS.iter().flat_map(|command| command.options.concat()).collect();
    let known: BTreeSet<&str> = known.into_iter().chain(["--version"]).collect();
    assert_eq!(known, options_in(USAGE));
}

#[test]
fn every_command_appears_in_the_help_and_in_every_script() {
    for command in &COMMANDS {
        assert!(USAGE.contains(&format!("gale-speed {}", command.name)), "{}", command.name);
        for shell in [Shell::Bash, Shell::Zsh, Shell::Fish] {
            assert!(script(shell).contains(command.name));
        }
    }
}
