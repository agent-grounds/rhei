// The names every part of the CLI uses, imported once at the crate root.
//
// Its own part because the parts are `include!`d into one module, so an import
// here serves every one of them: they are what the whole CLI is written in, not
// what the command line declares.

// §AR-source-file-size.3

use anyhow::{Context, Result};
use clap::{error::ErrorKind, Args, CommandFactory, Parser, Subcommand, ValueEnum};
use clap_complete::engine::{
    ArgValueCompleter, CompletionCandidate, PathCompleter, ValueCompleter,
};
use clap_complete::env::{
    Bash as CompletionBash, Elvish as CompletionElvish, EnvCompleter, Fish as CompletionFish,
    Powershell as CompletionPowerShell, Zsh as CompletionZsh,
};
use clap_complete::CompleteEnv;
use fs2::FileExt;
use indexmap::IndexMap;
use miette::{miette, Report, Result as MietteResult};

use minijinja::{Environment as MiniJinjaEnvironment, UndefinedBehavior};
#[cfg(unix)]
use nix::sys::signal::{self, Signal};
use notify::{Config, Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use regex::Regex;
use rhei_core::ast::{Metadata, TaskId, TaskTooling, TaskToolingEntry};
use rhei_core::callback::{CallbackContext, CallbackExecutor, ShellCallbackExecutor};
use rhei_core::task_tooling::{parse_tooling_entries, MCP_SERVERS_FIELD, SKILLS_FIELD};
use rhei_core::metadata::{
    author_task_metadata, frontmatter_to_json, keys_cleared_by_reset, MetadataForm,
    UnrepresentableValue,
};
use rhei_core::workspace;
use rhei_validator::{
    parse_execution_target, AgentConfig, CustomAgentProfile, ExecutionTarget, McpServerProfile,
    SkillProfile, StateMcpEntry, StateMcpEntryObject, StateSkillEntry, StateSkillEntryObject,
};
use serde::Deserialize;
use serde_yaml::{Mapping as YamlMapping, Value as YamlValue};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
