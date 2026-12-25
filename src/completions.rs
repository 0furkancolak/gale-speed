//! Scripts that let a shell complete commands and options.

use crate::cli::Shell;

#[cfg(test)]
mod tests;

struct Command {
    name: &'static str,
    /// One list per group of options, so that groups can be shared.
    options: &'static [&'static [&'static str]],
}

const TARGET: &[&str] = &["--port", "--key-file"];
const PLAN: &[&str] = &[
    "--direction",
    "--time",
    "--duration",
    "--omit",
    "--bytes",
    "--parallel",
    "--rate",
    "--buffer",
    "--udp",
    "--payload",
];
const SERVER: &[&str] =
    &["--bind", "--port", "--key-file", "--max-wait", "--max-duration", "--discoverable", "--discovery-port"];

const COMMANDS: [Command; 9] = [
    Command { name: "server", options: &[SERVER] },
    Command { name: "client", options: &[TARGET, PLAN, &["--plain", "--json", "--save"]] },
    Command { name: "ping", options: &[TARGET, &["--count", "--interval"]] },
    Command { name: "mtu", options: &[TARGET] },
    Command { name: "discover", options: &[&["--address", "--discovery-port", "--timeout"]] },
    Command { name: "monitor", options: &[TARGET, PLAN, &["--csv", "--every", "--count"]] },
    Command { name: "history", options: &[&["--limit"]] },
    Command { name: "compare", options: &[] },
    Command { name: "completions", options: &[] },
];

const GLOBAL_OPTIONS: &str = "--help --version";
const DIRECTIONS: &str = "each upload download both";
const SHELLS: &str = "bash zsh fish";

pub fn script(shell: Shell) -> String {
    match shell {
        Shell::Bash => bash(),
        Shell::Zsh => zsh(),
        Shell::Fish => fish(),
    }
}

fn names() -> String {
    COMMANDS.map(|command| command.name).join(" ")
}

impl Command {
    fn words(&self) -> String {
        if self.name == "completions" { SHELLS.to_owned() } else { self.options.concat().join(" ") }
    }
}

fn bash() -> String {
    let cases: String = COMMANDS
        .iter()
        .map(|command| format!("            {}) words=\"{}\" ;;\n", command.name, command.words()))
        .collect();
    let names = names();
    format!(
        r#"_gale_speed() {{
    local words=""
    if [ "$COMP_CWORD" -eq 1 ]; then
        words="{names} {GLOBAL_OPTIONS}"
    else
        case "${{COMP_WORDS[1]}}" in
{cases}        esac
    fi
    case "${{COMP_WORDS[COMP_CWORD-1]}}" in
        --direction) words="{DIRECTIONS}" ;;
        --key-file|--csv) words="" ;;
    esac
    COMPREPLY=($(compgen -W "$words" -- "${{COMP_WORDS[COMP_CWORD]}}"))
}}
complete -o default -F _gale_speed gale-speed"#
    )
}

fn zsh() -> String {
    let cases: String = COMMANDS
        .iter()
        .map(|command| format!("        {}) compadd -- {} ;;\n", command.name, command.words()))
        .collect();
    let names = names();
    format!(
        r#"#compdef gale-speed
_gale_speed() {{
    if (( CURRENT == 2 )); then
        compadd -- {names} {GLOBAL_OPTIONS}
        return
    fi
    case "${{words[CURRENT-1]}}" in
        --direction) compadd -- {DIRECTIONS}; return ;;
        --key-file|--csv) _files; return ;;
    esac
    case "${{words[2]}}" in
{cases}    esac
}}
if [ "$funcstack[1]" = "_gale_speed" ]; then
    _gale_speed "$@"
else
    compdef _gale_speed gale-speed
fi"#
    )
}

fn fish() -> String {
    let mut lines = vec![format!("complete -c gale-speed -n __fish_use_subcommand -f -a '{}'", names())];
    lines.extend(GLOBAL_OPTIONS.split(' ').map(|option| fish_option("__fish_use_subcommand", option)));
    for command in &COMMANDS {
        let condition = format!("'__fish_seen_subcommand_from {}'", command.name);
        lines.extend(command.options.concat().iter().map(|option| fish_option(&condition, option)));
    }
    lines.push(format!(
        "complete -c gale-speed -n '__fish_seen_subcommand_from completions' -f -a '{SHELLS}'"
    ));
    lines.join("\n")
}

fn fish_option(condition: &str, option: &str) -> String {
    let value = match option {
        "--direction" => format!(" -x -a '{DIRECTIONS}'"),
        "--key-file" | "--csv" => " -r".to_owned(),
        _ => String::new(),
    };
    format!("complete -c gale-speed -n {condition} -l {}{value}", option.trim_start_matches('-'))
}
