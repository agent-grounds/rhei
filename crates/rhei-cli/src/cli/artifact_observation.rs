// What a reading of the plan finds that a ticket's work left behind: the
// filesystem for `rhei run`, and for `rhei schedule` the filesystem plus what
// the projection's settled steps left. The ready scan's input check, the
// completion check and the halt report all ask it, so a projection decides
// readiness with the run's own functions rather than a copy of them.
//
// Its own part because it is the one seam between those decisions and the
// disk: everything that asks whether a declared artifact exists, or how many
// moves a ticket's ledger records, asks here.

// §FS-rhei-schedule.2 §AR-agent-orchestrator-workflow.3.3.3 §AR-source-file-size.3

/// What a schedule projection's settled steps left, held in memory and never
/// written: the files a run would find after them, and the moves its ledger
/// would record. §FS-rhei-schedule.2 §FS-rhei-schedule.5
#[derive(Default)]
struct ProjectedArtifacts {
    /// Every declared output, export and result a settled step left.
    files: HashSet<PathBuf>,
    /// Each ticket's projected moves, `(from, to)` in order, past its ledger.
    moves: HashMap<String, Vec<(String, String)>>,
}

/// Where a reading looks for what a ticket's work left: the filesystem, and for
/// a projection what its settled steps left beside it. A run's reading is
/// [`ArtifactObservation::DISK`]. §FS-rhei-schedule.2
#[derive(Clone, Copy)]
struct ArtifactObservation<'a> {
    projected: Option<&'a ProjectedArtifacts>,
}

impl<'a> ArtifactObservation<'a> {
    /// The filesystem alone: what every reading `rhei run` takes sees.
    const DISK: Self = Self { projected: None };

    /// The filesystem plus what a projection's settled steps left.
    fn projected(artifacts: &'a ProjectedArtifacts) -> Self {
        Self { projected: Some(artifacts) }
    }

    /// Whether a reading now would find `path`.
    fn exists(&self, path: &Path) -> bool {
        self.left(path) || path.exists()
    }

    /// Whether a reading now would find `path` with content in it.
    fn has_content(&self, path: &Path) -> bool {
        self.left(path) || file_has_content(path)
    }

    fn left(&self, path: &Path) -> bool {
        self.projected.is_some_and(|projected| projected.files.contains(path))
    }

    /// The moves a projection made of `task_id`, past what its ledger records:
    /// a re-entered state's new visit counts them, so its work reads as not yet
    /// done, as the ledger a run writes would make it. §FS-rhei-agents.3.2
    fn moves_of(&self, task_id: &str) -> &'a [(String, String)] {
        self.projected.and_then(|projected| projected.moves.get(task_id)).map_or(&[], Vec::as_slice)
    }

    /// Whether this is a projection's reading. A projection never consults a
    /// provider's availability. §FS-rhei-schedule.2
    fn is_projection(&self) -> bool {
        self.projected.is_some()
    }
}
