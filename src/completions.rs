//! Tab completion scripts for bash, zsh, fish and PowerShell, printed by
//! `--completions <shell>`. They are generated from the option table below,
//! so they follow the program instead of drifting from it.

/// What an option takes after it, which decides what completion offers.
#[derive(Clone, Copy, PartialEq)]
pub enum Arg {
    None,
    /// A list of line names separated by ':'.
    Modules,
    Logo,
    File,
    /// Free text, such as a list of colours.
    Text,
    Shell,
}

pub struct Opt {
    pub short: Option<char>,
    pub long: &'static str,
    pub arg: Arg,
    pub help: &'static str,
}

const fn opt(short: Option<char>, long: &'static str, arg: Arg, help: &'static str) -> Opt {
    Opt { short, long, arg, help }
}

/// Every option the program accepts, in the order of --help.
pub const OPTIONS: &[Opt] = &[
    opt(None, "short", Arg::None, "Shows only the main lines"),
    opt(None, "shorter", Arg::None, "Shows only OS, Kernel, Local IP and Locale"),
    opt(Some('s'), "structure", Arg::Modules, "Shows only the lines named, separated by ':'"),
    opt(None, "list-modules", Arg::None, "Lists the line names"),
    opt(Some('l'), "logo", Arg::Logo, "Uses another logo"),
    opt(Some('n'), "no-logo", Arg::None, "Hides the logo"),
    opt(None, "logo-file", Arg::File, "Uses a logo from a text file"),
    opt(None, "logo-colors", Arg::Text, "Colours for $1, $2... separated by ','"),
    opt(None, "list-logos", Arg::None, "Lists the logo names and the logo files folder"),
    opt(Some('j'), "json", Arg::None, "Prints the summary as JSON"),
    opt(None, "color", Arg::None, "Always uses colours"),
    opt(None, "no-color", Arg::None, "Never uses colours"),
    opt(None, "plain", Arg::None, "Never uses colours"),
    opt(None, "pipe", Arg::None, "Never uses colours"),
    opt(None, "config", Arg::File, "Reads this configuration file"),
    opt(None, "no-config", Arg::None, "Ignores the configuration file"),
    opt(None, "gen-config", Arg::None, "Writes a configuration file to fill in"),
    opt(None, "gen-config-force", Arg::None, "Writes a configuration file, replacing one"),
    opt(None, "completions", Arg::Shell, "Prints a tab completion script"),
    opt(None, "time", Arg::None, "Shows the local date and time"),
    opt(Some('h'), "help", Arg::None, "Shows the help"),
    opt(Some('V'), "version", Arg::None, "Shows the version"),
    opt(None, "about", Arg::None, "Shows the version and the credits"),
];

pub const SHELLS: &[&str] = &["bash", "zsh", "fish", "powershell"];

/// The script for `shell`, or None for a shell not supported.
pub fn script(shell: &str, name: &str, modules: &[&str], logos: &[&str]) -> Option<String> {
    Some(match shell {
        "bash" => bash(name, modules, logos),
        "zsh" => zsh(name, modules, logos),
        "fish" => fish(name, modules, logos),
        "powershell" | "pwsh" => powershell(name, modules, logos),
        _ => return None,
    })
}

/// The flags of every option taking `arg`, e.g. ["-l", "--logo"].
fn taking(arg: Arg) -> Vec<String> {
    OPTIONS.iter().filter(|o| o.arg == arg).flat_map(flags).collect()
}

fn flags(o: &Opt) -> Vec<String> {
    let mut v = vec![format!("--{}", o.long)];
    if let Some(c) = o.short {
        v.insert(0, format!("-{c}"));
    }
    v
}

fn bash(name: &str, modules: &[&str], logos: &[&str]) -> String {
    let all = OPTIONS.iter().flat_map(flags).collect::<Vec<_>>().join(" ");
    let takes = |arg: Arg| taking(arg).join("|");
    // Line names may hold spaces ("Local IP"): they live in an array, and are
    // offered with the space escaped so the shell keeps each as one word.
    let mods = modules.iter().map(|m| format!("'{m}'")).collect::<Vec<_>>().join(" ");
    let func = format!("_{}", name.replace('-', "_"));
    format!(
        r#"# bash completion for {name}. Load it with:
#   source <({name} --completions bash)
{func}() {{
    local cur=${{COMP_WORDS[COMP_CWORD]}} prev=${{COMP_WORDS[COMP_CWORD-1]}}
    case $prev in
        {logo})
            COMPREPLY=($(compgen -W "{logos}" -- "$cur")); return ;;
        {modules_opts})
            local m mods=({mods})
            COMPREPLY=()
            for m in "${{mods[@]}}"; do [[ $m == "$cur"* ]] && COMPREPLY+=("${{m// /\\ }}"); done
            return ;;
        {files})
            COMPREPLY=($(compgen -f -- "$cur")); return ;;
        {shell})
            COMPREPLY=($(compgen -W "{shells}" -- "$cur")); return ;;
        {text})
            return ;;
    esac
    COMPREPLY=($(compgen -W "{all}" -- "$cur"))
}}
complete -o filenames -F {func} {name}
"#,
        logo = takes(Arg::Logo),
        logos = logos.join(" "),
        modules_opts = takes(Arg::Modules),
        files = takes(Arg::File),
        shell = takes(Arg::Shell),
        shells = SHELLS.join(" "),
        text = takes(Arg::Text),
    )
}

fn zsh(name: &str, modules: &[&str], logos: &[&str]) -> String {
    let esc = |s: &str| s.replace('\'', "'\\''").replace('[', "\\[").replace(']', "\\]").replace(':', "\\:");
    let mods = modules.iter().map(|m| format!("'{}'", m.replace(' ', "\\ "))).collect::<Vec<_>>().join(" ");
    let mut specs = Vec::new();
    for o in OPTIONS {
        let action = match o.arg {
            Arg::None => String::new(),
            Arg::Modules => format!(":lines:_sequence -s \\: compadd -- {mods}"),
            Arg::Logo => format!(":logo:({})", logos.join(" ")),
            Arg::File => ":file:_files".into(),
            Arg::Text => ":colours: ".into(),
            Arg::Shell => format!(":shell:({})", SHELLS.join(" ")),
        };
        let help = esc(o.help);
        match o.short {
            Some(c) => specs.push(format!("'(-{c} --{l})'{{-{c},--{l}}}'[{help}]{action}'", l = o.long)),
            None => specs.push(format!("'--{}[{help}]{action}'", o.long)),
        }
    }
    format!(
        "#compdef {name}\n# zsh completion for {name}. Save it as _{name} in a folder of $fpath, or load it with:\n#   source <({name} --completions zsh)\n_{name}() {{\n  _arguments -s \\\n    {}\n}}\nif [[ $zsh_eval_context[-1] == loadautofunc ]]; then\n  _{name} \"$@\"\nelse\n  compdef _{name} {name}\nfi\n",
        specs.join(" \\\n    ")
    )
}

fn fish(name: &str, modules: &[&str], logos: &[&str]) -> String {
    let mut out = format!("# fish completion for {name}. Save it as ~/.config/fish/completions/{name}.fish, or run:\n#   {name} --completions fish | source\ncomplete -c {name} -f\n");
    let q = |s: &str| format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'"));
    for o in OPTIONS {
        let mut line = format!("complete -c {name}");
        if let Some(c) = o.short {
            line += &format!(" -s {c}");
        }
        line += &format!(" -l {} -d {}", o.long, q(o.help));
        match o.arg {
            Arg::None => {}
            // Quoted one by one, so "Local IP" stays one candidate.
            Arg::Modules => line += &format!(" -x -a \"{}\"", modules.iter().map(|m| format!("'{m}'")).collect::<Vec<_>>().join(" ")),
            Arg::Logo => line += &format!(" -x -a {}", q(&logos.join(" "))),
            Arg::File => line += " -r -F",
            Arg::Text => line += " -x",
            Arg::Shell => line += &format!(" -x -a {}", q(&SHELLS.join(" "))),
        }
        out += &line;
        out.push('\n');
    }
    out
}

fn powershell(name: &str, modules: &[&str], logos: &[&str]) -> String {
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let list = |l: &[&str]| l.iter().map(|s| q(s)).collect::<Vec<_>>().join(", ");
    let options = OPTIONS
        .iter()
        .flat_map(|o| flags(o).into_iter().map(move |f| format!("        @({}, {})", q(&f), q(o.help))))
        .collect::<Vec<_>>()
        .join(",\n");
    let takes = |arg: Arg| taking(arg).iter().map(|f| q(f)).collect::<Vec<_>>().join(", ");
    format!(
        r#"# PowerShell completion for {name}. Add this line to your profile ($PROFILE):
#   {name} --completions powershell | Out-String | Invoke-Expression
Register-ArgumentCompleter -Native -CommandName {name}, {name}.exe -ScriptBlock {{
    param($word, $ast, $cursor)
    $words = @($ast.CommandElements | ForEach-Object {{ $_.ToString() }})
    $prev = if ($word) {{ $words[-2] }} else {{ $words[-1] }}
    $offer = {{
        param($items, $type)
        $items | Where-Object {{ $_ -like "$word*" }} | ForEach-Object {{
            $text = if ($_ -match '\s') {{ "'$_'" }} else {{ $_ }}
            [System.Management.Automation.CompletionResult]::new($text, $_, $type, $_)
        }}
    }}
    if (@({logo}) -contains $prev) {{ return & $offer @({logos}) 'ParameterValue' }}
    if (@({modules_opts}) -contains $prev) {{ return & $offer @({modules}) 'ParameterValue' }}
    if (@({shell}) -contains $prev) {{ return & $offer @({shells}) 'ParameterValue' }}
    if (@({files}) -contains $prev) {{ return }}
    if (@({text}) -contains $prev) {{ return }}
    $options = @(
{options}
    )
    $options | Where-Object {{ $_[0] -like "$word*" }} | ForEach-Object {{
        [System.Management.Automation.CompletionResult]::new($_[0], $_[0], 'ParameterName', $_[1])
    }}
}}
"#,
        logo = takes(Arg::Logo),
        logos = list(logos),
        modules_opts = takes(Arg::Modules),
        modules = list(modules),
        shell = takes(Arg::Shell),
        shells = list(SHELLS),
        files = takes(Arg::File),
        text = takes(Arg::Text),
    )
}
