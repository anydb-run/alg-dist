//! Sans-IO QuePaxa witness-group consensus engine.
#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]

mod config;
mod durable;
mod error;
mod msg;
mod proposal;
mod proposer;
mod register;
mod replica;

pub use config::{ConfigCmd, VoterConfig, VoterPhase};
pub use durable::{PersistId, PersistMode, PersistRecord, Snapshot, crc32, crc32_slices};
pub use error::{ConsensusErr, ConsensusResult};
pub use msg::{Envelope, Msg};
pub use proposal::{
  FIRST_STEP, LEADER_PRIORITY, MAX_STEP, PriorityRng, Proposal, Slot, Step, ValueKey,
};
pub use proposer::{Progress, ProposerRole, QuorumSpec, Reply, SlotProposer};
pub use register::{Register, Summary};
pub use replica::{Action, CFG_LAG, ConsensusCfg, DropReason, Input, MAX_WITNESS_MEMBER, Replica};
