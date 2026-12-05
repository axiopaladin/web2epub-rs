//! CLI argument parsing: parses argv into a static options struct.

/// Parsed command-line options.
pub struct CliOptions {
    pub url: String,
    pub output: String,
    pub verbose: bool,
    pub split_volumes: bool,
    pub guess_volumes: bool,
}

const HELP_TEXT: &str = concat!(
    "Usage: web2epub -u <story_url> [options]\n",
    "\n",
    "Options:\n",
    "  -h, --help\n",
    "      Print this help message and exit.\n",
    "  -v, --verbose\n",
    "      Print extra details to STDERR during operation.\n",
    "  -o, --output <file>\n",
    "      Write EPUB to <file>.epub instead of the default <story_title>.epub.\n",
    "  --split-volumes\n",
    "      Instead of a single EPUB with all volumes, output one EPUB per volume.\n",
    "  --guess-volumes\n",
    "      EXPERIMENTAL: Infer volume boundaries from chapter titles.\n",
);

/// Parse `std::env::args()` into `CliOptions`. Exits on help or missing URL.
pub fn parse_args(argv: Vec<String>) -> CliOptions {
    let mut url = String::new();
    let mut output = String::new();
    let mut verbose = false;
    let mut guess_volumes = false;
    let mut split_volumes = false;
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "-u" | "--url" => {
                if i + 1 < argv.len() {
                    i += 1;
                    url = argv[i].clone();
                }
            }
            "-o" | "--output" => {
                if i + 1 < argv.len() {
                    i += 1;
                    output = argv[i].clone();
                }
            }
            "--split-volumes" => split_volumes = true,
            "--guess-volumes" => guess_volumes = true,
            "-v" | "--verbose" => verbose = true,
            "-h" | "--help" | "-?" => {
                println!("{}", HELP_TEXT);
                std::process::exit(0);
            }
            _ => {}
        }
        i += 1;
    }

    if url.is_empty() {
        eprintln!("{}", HELP_TEXT);
        std::process::exit(1);
    }

    return CliOptions {
        url,
        output,
        verbose,
        split_volumes,
        guess_volumes,
    };
}
