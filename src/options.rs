pub struct Options {
    pub play_white: bool,
    pub thread_count: usize,
    pub depth: usize,
    pub force_white_bottom: bool,
    pub run_tui: bool,
    pub pvp: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            play_white: true,
            thread_count: 20,
            depth: 6,
            force_white_bottom: false,
            run_tui: false,
            pvp: false,
        }
    }
}

