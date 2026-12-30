#[test]
fn provider_revision_race_begins_no_mutation_and_is_stale() {
    struct Race(InMemoryAdapter);
    impl IntegrationAdapter for Race {
        fn capabilities(&self) -> Vec<Capability> {
            self.0.capabilities()
        }
        fn preflight(&self, p: &ActionPlan) -> Result<ExecutionPreflight, AdapterError> {
            self.0.preflight(p)
        }
        fn apply(&mut self, a: &Action) -> Result<ProviderReceipt, AdapterError> {
            self.0
                .context
                .objects
                .iter_mut()
                .find(|o| o.id == a.target)
                .unwrap()
                .revision = Some(Revision(99));
            self.0.apply(a)
        }
    }
    let (plan, adapter, mut ledger) = setup();
    let mut adapter = Race(adapter);
    let result = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(result.status, ExecutionStatus::Stale);
    assert!(adapter.0.applied.is_empty());
}
#[test]
fn indeterminate_provider_response_requires_reconciliation() {
    struct Unknown(InMemoryAdapter);
    impl IntegrationAdapter for Unknown {
        fn capabilities(&self) -> Vec<Capability> {
            self.0.capabilities()
        }
        fn preflight(&self, p: &ActionPlan) -> Result<ExecutionPreflight, AdapterError> {
            self.0.preflight(p)
        }
        fn apply(&mut self, _: &Action) -> Result<ProviderReceipt, AdapterError> {
            Err(AdapterError::Indeterminate)
        }
    }
    let (plan, adapter, mut ledger) = setup();
    let mut adapter = Unknown(adapter);
    let result = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(result.status, ExecutionStatus::RecoveryRequired);
    assert_eq!(
        ledger.state(&result.plan_id),
        Some(OperationalState::Executing)
    );
}
#[path = "../../../tests/support/mod.rs"]
mod support;
use cerebri_integrations::*;
use cerebri_planner::*;
use cerebri_types::*;
use support::*;

fn setup() -> (AuthorizedActionPlan, InMemoryAdapter, InMemoryActionLedger) {
    let input = request();
    let plan = action_plan(&input);
    let auth = authorization(&input, &plan);
    (
        plan.authorize(&auth).unwrap(),
        InMemoryAdapter::new(input.context, auth),
        InMemoryActionLedger::default(),
    )
}

fn move_request() -> PlanningRequest {
    use cerebri_constraints::{Fact, FactValue};
    let mut input = request();
    input.operation = Operation::Move;
    input.context.objects.remove(0);
    let object = input.context.objects[0].clone();
    input.target_ids = vec![object.id.clone()];
    input.duration.value = FieldState::known(cerebri_temporal::Duration::seconds(3600).unwrap());
    input.planning_capability.mutations = vec![MutationGrant {
        object_id: object.id.clone(),
        calendar_id: object.calendar_id,
        integration_id: object.integration_id,
        kind: MutationKind::MoveEvent,
    }];
    input.context.facts.push(Fact {
        id: FactId::new("scheduled").unwrap(),
        object_id: object.id,
        value: FactValue::ScheduledTime(range("2026-10-01T09:00:00Z", "2026-10-01T10:00:00Z")),
        provenance: Provenance::IntegrationFact,
    });
    input
}

#[test]
fn provider_move_refreshes_snapshot_facts_for_subsequent_planning() {
    let mut input = move_request();
    let proposed = ProposedPlan::from_placements(
        &input,
        vec![placement(
            "busy",
            "2026-10-01T10:00:00Z",
            "2026-10-01T11:00:00Z",
        )],
    );
    let plan = proposed
        .validate(&input.context)
        .unwrap()
        .into_action_plan()
        .unwrap();
    let auth = authorization(&input, &plan);
    let mut adapter = InMemoryAdapter::new(input.context.clone(), auth.clone());
    let result = execute(
        plan.authorize(&auth).unwrap(),
        &mut adapter,
        &mut InMemoryActionLedger::default(),
    );
    assert_eq!(result.status, ExecutionStatus::Executed);
    input.context = adapter.context;
    assert_eq!(validate_request(&input).state, ValidationState::Valid);
    assert_eq!(input.context.revision, Revision(2));
}

#[test]
fn sequential_moves_require_a_free_slot_even_if_the_final_calendar_is_valid() {
    use cerebri_constraints::FactValue;
    for occupied in [false, true] {
        let mut input = move_request();
        input.budget.max_moved_objects = 2;
        let mut second = input.context.objects[0].clone();
        second.id = PlanningObjectId::new("second").unwrap();
        second.time.value = FieldState::known(if occupied {
            range("2026-10-01T10:00:00Z", "2026-10-01T11:00:00Z")
        } else {
            range("2026-10-01T11:00:00Z", "2026-10-01T12:00:00Z")
        });
        input.target_ids.push(second.id.clone());
        let mut grant = input.planning_capability.mutations[0].clone();
        grant.object_id = second.id.clone();
        input.planning_capability.mutations.push(grant);
        input.context.objects.push(second);
        let plan = ProposedPlan::from_placements(
            &input,
            vec![
                placement("busy", "2026-10-01T10:00:00Z", "2026-10-01T11:00:00Z"),
                placement("second", "2026-10-01T09:00:00Z", "2026-10-01T10:00:00Z"),
            ],
        )
        .validate(&input.context)
        .unwrap()
        .into_action_plan()
        .unwrap();
        let auth = authorization(&input, &plan);
        let mut adapter = InMemoryAdapter::new(input.context.clone(), auth.clone());
        let result = execute(
            plan.authorize(&auth).unwrap(),
            &mut adapter,
            &mut InMemoryActionLedger::default(),
        );
        if occupied {
            assert_eq!(result.status, ExecutionStatus::Rejected);
            assert!(adapter.applied.is_empty());
            assert_eq!(adapter.context, input.context);
        } else {
            assert_eq!(result.status, ExecutionStatus::Executed);
            assert_eq!(adapter.applied.len(), 2);
            assert_eq!(
                adapter.context.facts[0].value,
                FactValue::ScheduledTime(range("2026-10-01T10:00:00Z", "2026-10-01T11:00:00Z"))
            );
        }
    }
}
#[test]
fn authorized_plan_executes_and_replay_begins_no_new_mutation() {
    let (plan, mut adapter, mut ledger) = setup();
    let input = request();
    let duplicate = action_plan(&input)
        .authorize(&adapter.authorization)
        .unwrap();
    let result = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(result.status, ExecutionStatus::Executed);
    assert_eq!(result.actions[0].status, ActionStatus::Succeeded);
    assert_eq!(
        ledger.state(&result.plan_id),
        Some(OperationalState::Executed)
    );
    assert_eq!(ledger.result(&result.plan_id), Some(&result));
    let replay = execute(duplicate, &mut adapter, &mut ledger);
    assert_eq!(
        replay.error,
        Some(ExecutionError::Ledger(LedgerError::Replay))
    );
    assert_eq!(adapter.applied.len(), 1);
}
#[test]
fn stale_authorized_plan_is_rejected_before_side_effect() {
    let (plan, mut adapter, mut ledger) = setup();
    adapter.context.revision.0 += 1;
    let result = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(result.status, ExecutionStatus::Stale);
    assert!(adapter.applied.is_empty());
    assert!(
        result
            .actions
            .iter()
            .all(|a| a.status == ActionStatus::Skipped)
    );
}
#[test]
fn restoring_a_grant_cannot_replay_a_rejected_execution_claim() {
    let (plan, mut adapter, mut ledger) = setup();
    let original = adapter.authorization.clone();
    let duplicate = action_plan(&request()).authorize(&original).unwrap();
    adapter.authorization.execution_grants.clear();
    let rejected = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(rejected.status, ExecutionStatus::Rejected);
    assert_eq!(
        ledger.state(&rejected.plan_id),
        Some(OperationalState::Rejected)
    );
    assert!(
        rejected
            .actions
            .iter()
            .all(|action| action.status == ActionStatus::Skipped)
    );
    adapter.authorization = original;
    let retry = execute(duplicate, &mut adapter, &mut ledger);
    assert_eq!(retry.plan_id, rejected.plan_id);
    assert_eq!(
        retry.error,
        Some(ExecutionError::Ledger(LedgerError::Replay))
    );
    assert_eq!(ledger.result(&rejected.plan_id), Some(&rejected));
    assert!(adapter.applied.is_empty());
}

#[test]
fn revoked_authorization_confirmation_policy_or_adapter_capability_blocks_execution() {
    for variant in 0..4 {
        let (plan, mut adapter, mut ledger) = setup();
        match variant {
            0 => adapter.authorization.execution_grants.clear(),
            1 => adapter.authorization.confirmed_plan_ids.clear(),
            2 => adapter.authorization.policy.policy_version.0 += 1,
            _ => adapter.supported.clear(),
        }
        let result = execute(plan, &mut adapter, &mut ledger);
        assert_eq!(result.status, ExecutionStatus::Rejected);
        assert!(adapter.applied.is_empty());
    }
}
fn multi_action_setup() -> (AuthorizedActionPlan, InMemoryAdapter) {
    let mut input = request();
    let original = input.context.objects[0].clone();
    for id in ["second", "third"] {
        let mut object = original.clone();
        object.id = PlanningObjectId::new(id).unwrap();
        input.target_ids.push(object.id.clone());
        let mut grant = input.planning_capability.mutations[0].clone();
        grant.object_id = object.id.clone();
        input.planning_capability.mutations.push(grant);
        input.context.objects.push(object);
    }
    let proposed = ProposedPlan::from_placements(
        &input,
        vec![
            placement("new-event", "2026-10-01T10:00:00Z", "2026-10-01T10:30:00Z"),
            placement("second", "2026-10-01T10:30:00Z", "2026-10-01T11:00:00Z"),
            placement("third", "2026-10-01T11:00:00Z", "2026-10-01T11:30:00Z"),
        ],
    );
    let plan = proposed
        .validate(&input.context)
        .unwrap()
        .into_action_plan()
        .unwrap();
    let auth = authorization(&input, &plan);
    (
        plan.authorize(&auth).unwrap(),
        InMemoryAdapter::new(input.context, auth),
    )
}

#[test]
fn multi_action_partial_failure_preserves_order_and_skips_remaining_actions() {
    let (plan, mut adapter) = multi_action_setup();
    adapter.fail_on = Some(PlanningObjectId::new("second").unwrap());
    let mut ledger = InMemoryActionLedger::default();
    let result = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(result.status, ExecutionStatus::Partial);
    assert_eq!(
        result
            .actions
            .iter()
            .map(|a| a.status.clone())
            .collect::<Vec<_>>(),
        vec![
            ActionStatus::Succeeded,
            ActionStatus::Failed,
            ActionStatus::Skipped
        ]
    );
    assert_eq!(adapter.applied.len(), 1);
    assert_eq!(
        ledger.state(&result.plan_id),
        Some(OperationalState::Failed)
    );
}
#[test]
fn provider_checks_object_revision_atomically_and_deduplicates() {
    let input = request();
    let plan = action_plan(&input);
    let auth = authorization(&input, &plan);
    let mut adapter = InMemoryAdapter::new(input.context, auth);
    let action = &plan.actions()[0];
    let first = adapter.apply(action).unwrap();
    assert_eq!(adapter.apply(action).unwrap(), first);
    assert_eq!(adapter.applied.len(), 1);
    let mut changed = action.clone();
    changed.idempotency_key = IdempotencyKey::new("different-key").unwrap();
    assert_eq!(adapter.apply(&changed), Err(AdapterError::Stale));
}
#[test]
fn create_promotes_prospective_identity_to_existing_state() {
    let input = request();
    let plan = action_plan(&input);
    let auth = authorization(&input, &plan);
    let mut adapter = InMemoryAdapter::new(input.context, auth);
    let action = &plan.actions()[0];
    assert!(action.expected_revision.is_none());
    assert!(
        adapter
            .context
            .objects
            .iter()
            .find(|o| o.id == action.target)
            .unwrap()
            .revision
            .is_none()
    );
    let receipt = adapter.apply(action).unwrap();
    let object = adapter
        .context
        .objects
        .iter()
        .find(|o| o.id == action.target)
        .unwrap();
    assert_eq!(object.revision, Some(receipt.revision));
    assert_eq!(object.time.provenance, Provenance::IntegrationFact);
}
#[test]
fn mock_rejects_existing_create_and_prospective_move_update_delete() {
    let input = request();
    let plan = action_plan(&input);
    let base = &plan.actions()[0];
    let range = range("2026-10-01T10:00:00Z", "2026-10-01T10:30:00Z");
    for kind in [
        EventAction::MoveEvent { range },
        EventAction::UpdateEvent { range },
        EventAction::DeleteEvent,
        EventAction::CreateEvent { range },
    ] {
        let mut adapter = InMemoryAdapter::new(input.context.clone(), authorization(&input, &plan));
        let mut action = base.clone();
        action.action = kind;
        if matches!(action.action, EventAction::CreateEvent { .. }) {
            action.expected_revision = Some(Revision(7));
            adapter
                .context
                .objects
                .iter_mut()
                .find(|o| o.id == action.target)
                .unwrap()
                .revision = action.expected_revision;
        }
        let before = adapter.context.clone();
        assert_eq!(adapter.apply(&action), Err(AdapterError::Stale));
        assert_eq!(adapter.context, before);
        assert!(adapter.applied.is_empty());
    }
}
#[test]
fn unavailable_ledger_prevents_side_effects() {
    struct Unavailable;
    impl ActionLedger for Unavailable {
        fn claim(&mut self, _: &ActionPlan) -> Result<(), LedgerError> {
            Err(LedgerError::Unavailable)
        }
        fn finish(&mut self, _: &ExecutionResult) -> Result<(), LedgerError> {
            Err(LedgerError::Unavailable)
        }
    }
    let (plan, mut adapter, _) = setup();
    let result = execute(plan, &mut adapter, &mut Unavailable);
    assert_eq!(result.status, ExecutionStatus::Rejected);
    assert!(adapter.applied.is_empty());
}
#[test]
fn lost_completion_record_requires_recovery_and_retains_replay_claim() {
    struct LostFinish(InMemoryActionLedger);
    impl ActionLedger for LostFinish {
        fn claim(&mut self, p: &ActionPlan) -> Result<(), LedgerError> {
            self.0.claim(p)
        }
        fn finish(&mut self, _: &ExecutionResult) -> Result<(), LedgerError> {
            Err(LedgerError::Unavailable)
        }
    }
    let (plan, mut adapter, ledger) = setup();
    let input = request();
    let replay = action_plan(&input)
        .authorize(&adapter.authorization)
        .unwrap();
    let mut ledger = LostFinish(ledger);
    let result = execute(plan, &mut adapter, &mut ledger);
    assert_eq!(result.status, ExecutionStatus::RecoveryRequired);
    assert_eq!(result.actions[0].status, ActionStatus::Succeeded);
    assert_eq!(
        execute(replay, &mut adapter, &mut ledger).error,
        Some(ExecutionError::Ledger(LedgerError::Replay))
    );
    assert_eq!(adapter.applied.len(), 1);
}

#[test]
fn multi_action_refresh_allows_own_writes_and_stops_on_revocation() {
    struct Changing(InMemoryAdapter, u8);
    impl IntegrationAdapter for Changing {
        fn capabilities(&self) -> Vec<Capability> {
            self.0.capabilities()
        }
        fn preflight(&self, plan: &ActionPlan) -> Result<ExecutionPreflight, AdapterError> {
            self.0.preflight(plan)
        }
        fn apply(&mut self, action: &Action) -> Result<ProviderReceipt, AdapterError> {
            let receipt = self.0.apply(action)?;
            if self.0.applied.len() == 1 {
                match self.1 {
                    1 => self.0.authorization.execution_grants.clear(),
                    2 => self.0.authorization.confirmed_plan_ids.clear(),
                    3 => self.0.authorization.policy.policy_version.0 += 1,
                    4 => self.0.supported.clear(),
                    5 => self.0.authorization.source_revision.0 += 1,
                    6 => {
                        self.0
                            .context
                            .objects
                            .iter_mut()
                            .find(|o| o.id.as_str() == "second")
                            .unwrap()
                            .revision = Some(Revision(17))
                    }
                    7 => {
                        // Fresh authorization for a new snapshot cannot validate a new conflict.
                        let busy = self
                            .0
                            .context
                            .objects
                            .iter_mut()
                            .find(|o| o.id.as_str() == "busy")
                            .unwrap();
                        busy.time.value = FieldState::known(range(
                            "2026-10-01T10:30:00Z",
                            "2026-10-01T11:00:00Z",
                        ));
                        self.0.context.revision.0 += 1;
                        self.0.authorization.source_revision = self.0.context.revision;
                    }
                    8 => self.0.context.objects[0].revision = Some(Revision(42)),
                    9 => {
                        self.0.context.objects[0].time.value =
                            FieldState::known(range("2026-10-01T11:30:00Z", "2026-10-01T12:00:00Z"))
                    }
                    _ => {}
                }
            }
            Ok(receipt)
        }
    }
    for variant in 0..=9 {
        let (plan, initial) = multi_action_setup();
        let mut adapter = Changing(initial, variant);
        let mut ledger = InMemoryActionLedger::default();
        let result = execute(plan, &mut adapter, &mut ledger);
        if variant == 0 {
            assert_eq!(result.status, ExecutionStatus::Executed);
            assert_eq!(adapter.0.applied.len(), 3);
            continue;
        }
        assert_eq!(result.status, ExecutionStatus::Partial);
        assert_eq!(result.actions[0].status, ActionStatus::Succeeded);
        assert!(result.actions[0].provider.is_some());
        assert!(
            result.actions[1..]
                .iter()
                .all(|a| a.status == ActionStatus::Skipped && a.provider.is_none())
        );
        let error = match variant {
            1 | 2 => ExecutionError::Preconditions(PlanError::Unauthorized),
            3 => ExecutionError::Preconditions(PlanError::PolicyChanged),
            4 => ExecutionError::Adapter(AdapterError::UnsupportedCapability),
            _ => ExecutionError::Preconditions(PlanError::Stale),
        };
        assert_eq!(result.error, Some(error));
        assert_eq!(ledger.result(&result.plan_id), Some(&result));
        let (retry, _) = multi_action_setup();
        assert_eq!(
            execute(retry, &mut adapter, &mut ledger).error,
            Some(ExecutionError::Ledger(LedgerError::Replay))
        );
        assert_eq!(adapter.0.applied.len(), 1);
    }
}

// A single-plan fixture, not a production ledger. The provider and worker
// write independent records so recovery cannot infer an effect from a claim.
#[test]
#[cfg(unix)]
fn process_loss_preserves_claim_and_provider_receipt_after_revocation() {
    use std::fs::{self, File};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn fixture_worker() -> bool {
        std::env::var_os("CEREBRI_FIXTURE_WORKER").is_some_and(|path| {
            let path = PathBuf::from(path);
            path == std::env::current_dir().unwrap()
                && path == std::env::temp_dir()
                && path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("cerebri-restart-"))
        })
    }

    struct Journal(PathBuf);
    impl ActionLedger for Journal {
        fn claim(&mut self, plan: &ActionPlan) -> Result<(), LedgerError> {
            let keys = plan
                .actions()
                .iter()
                .map(|a| &a.idempotency_key)
                .collect::<Vec<_>>();
            let file = File::create_new(self.0.join("claim")).map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    LedgerError::Replay
                } else {
                    LedgerError::Unavailable
                }
            })?;
            serde_json::to_writer(&file, &(plan.id(), keys))
                .map_err(|_| LedgerError::Unavailable)?;
            file.sync_all().map_err(|_| LedgerError::Unavailable)
        }
        fn finish(&mut self, result: &ExecutionResult) -> Result<(), LedgerError> {
            // Stop only the disposable worker, before it records completion.
            if fixture_worker() {
                assert_eq!(result.status, ExecutionStatus::Partial);
                assert_eq!(
                    result.error,
                    Some(ExecutionError::Preconditions(PlanError::Unauthorized))
                );
                let pending = File::create_new(self.0.join("pending")).unwrap();
                serde_json::to_writer(&pending, result).unwrap();
                pending.sync_all().unwrap();
                std::process::exit(19);
            }
            let file = File::create_new(self.0.join("completion"))
                .map_err(|_| LedgerError::InvalidTransition)?;
            serde_json::to_writer(&file, result).map_err(|_| LedgerError::Unavailable)?;
            file.sync_all().map_err(|_| LedgerError::Unavailable)
        }
    }

    struct Provider<'a>(&'a Path, InMemoryAdapter);
    impl IntegrationAdapter for Provider<'_> {
        fn capabilities(&self) -> Vec<Capability> {
            self.1.capabilities()
        }
        fn preflight(&self, plan: &ActionPlan) -> Result<ExecutionPreflight, AdapterError> {
            self.1.preflight(plan)
        }
        fn apply(&mut self, action: &Action) -> Result<ProviderReceipt, AdapterError> {
            assert!(self.1.applied.is_empty(), "unexpected second provider call");
            let receipt = self.1.apply(action)?;
            let file = File::create_new(self.0.join("receipt")).unwrap();
            serde_json::to_writer(&file, &(&action.idempotency_key, &receipt)).unwrap();
            file.sync_all().unwrap();
            self.1.authorization.execution_grants.clear();
            Ok(receipt)
        }
    }

    let (plan, adapter) = multi_action_setup();
    if fixture_worker() {
        let dir = std::env::current_dir().unwrap();
        execute(
            plan,
            &mut Provider(&dir, adapter),
            &mut Journal(dir.clone()),
        );
        panic!("worker returned before interrupted finish");
    }
    let dir = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("cerebri-restart-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let status = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "process_loss_preserves_claim_and_provider_receipt_after_revocation",
        ])
        .current_dir(&dir)
        .env_clear()
        .env("CEREBRI_FIXTURE_WORKER", &dir)
        .env("HOME", &dir)
        .env("TMPDIR", &dir)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(19));
    assert!(!dir.join("completion").exists());
    let (plan_id, keys): (PlanId, Vec<IdempotencyKey>) =
        serde_json::from_slice(&fs::read(dir.join("claim")).unwrap()).unwrap();
    assert_eq!(&plan_id, plan.plan().id());
    assert_eq!(
        keys,
        plan.plan()
            .actions()
            .iter()
            .map(|a| a.idempotency_key.clone())
            .collect::<Vec<_>>()
    );

    let mut reopened = Journal(dir.clone());
    let mut fresh = Provider(&dir, adapter);
    let replay = execute(plan, &mut fresh, &mut reopened);
    assert_eq!(
        replay.error,
        Some(ExecutionError::Ledger(LedgerError::Replay))
    );
    assert!(fresh.1.applied.is_empty());
    assert!(!dir.join("completion").exists());

    // Only the independently committed first effect can be reconciled.
    let (key, receipt): (IdempotencyKey, ProviderReceipt) =
        serde_json::from_slice(&fs::read(dir.join("receipt")).unwrap()).unwrap();
    assert_eq!(key, keys[0]);
    let (original, _) = multi_action_setup();
    let reconciled: ExecutionResult =
        serde_json::from_slice(&fs::read(dir.join("pending")).unwrap()).unwrap();
    assert_eq!(reconciled.plan_id, plan_id);
    assert_eq!(reconciled.status, ExecutionStatus::Partial);
    assert_eq!(reconciled.actions.len(), keys.len());
    for (action, outcome) in original.plan().actions().iter().zip(&reconciled.actions) {
        assert_eq!(action.id, outcome.action_id);
        assert_eq!(action.idempotency_key, outcome.idempotency_key);
        if outcome.idempotency_key == key {
            assert_eq!(outcome.status, ActionStatus::Succeeded);
            assert_eq!(outcome.provider.as_ref(), Some(&receipt));
        } else {
            assert_eq!(outcome.status, ActionStatus::Skipped);
            assert!(outcome.provider.is_none());
        }
    }
    reopened.finish(&reconciled).unwrap();
    assert_eq!(
        reopened.finish(&reconciled),
        Err(LedgerError::InvalidTransition)
    );
    let saved: ExecutionResult =
        serde_json::from_slice(&fs::read(dir.join("completion")).unwrap()).unwrap();
    assert_eq!(saved, reconciled);
    assert_eq!(saved.actions[0].provider.as_ref(), Some(&receipt));
    assert_eq!(reopened.claim(original.plan()), Err(LedgerError::Replay));
    for name in ["claim", "receipt", "pending", "completion"] {
        fs::remove_file(dir.join(name)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
