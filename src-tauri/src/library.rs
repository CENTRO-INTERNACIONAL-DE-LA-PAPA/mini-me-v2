//! The shared Trait library and the Mini-Mes built from it. Definitions are data: the
//! built-in ones are embedded from `library/builtin.json`, and user-made ones are added by
//! `user_library`.

pub mod user_library;

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::app::features::FEATURES;

/// Assistant, who answers when routing has no mentioned or confident choice.
pub const FALLBACK_MINI_ME: Uuid = Uuid::from_u128(0x5f0c8a2e_6d1b_4b7e_9a43_2c8e1f0d7b03);
/// Scribe, who drafts reports from a Conversation.
pub const SCRIBE: Uuid = Uuid::from_u128(0x5f0c8a2e_6d1b_4b7e_9a43_2c8e1f0d7b01);

/// Offers every model tool to the Trait's AI model; the only adapter user-made Traits run on.
pub const PROMPT_ADAPTER: &str = "prompt";
pub const CODE_ADAPTER: &str = "code";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TraitDef {
    pub id: Uuid,
    /// An imperative verb in Title Case.
    pub name: String,
    pub description: String,
    pub color: String,
    /// The name of one of the UI's Trait icons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The sidecar adapter that runs this Trait.
    pub adapter: String,
    pub instructions: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_flag: Option<String>,
}

/// Which heading the `@` list shows a Mini-Me under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MiniMeGroup {
    Thinking,
    Literature,
    Data,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MiniMeColors {
    pub tint: String,
    pub solid: String,
    pub ink: String,
}

/// The part a Mini-Me's avatar draws for each layer, by layer name; the UI owns the layers and
/// the part files. The body takes the Mini-Me's `solid` colour and the freckles its `ink`.
pub type MiniMeAvatar = BTreeMap<String, String>;

/// A node in a Workflow: a Trait Step or a control Step. In JSON a Step without `type` is a
/// Trait Step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "serde_json::Map<String, serde_json::Value>")]
pub struct Step {
    /// Unique within its Workflow.
    pub id: String,
    /// The name a control Step is shown with; Trait Steps show their Trait's name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(flatten)]
    pub kind: StepKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StepKind {
    Trait {
        #[serde(rename = "trait")]
        trait_id: Uuid,
    },
    Approval {
        prompt: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        answer: Option<ApprovalAnswer>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        questions_by: Option<QuestionsBy>,
    },
    Condition {
        question: String,
        branches: Vec<Branch>,
    },
    Loop {
        question: String,
        max_iterations: u32,
        steps: Vec<Step>,
    },
    Parallel {
        branches: Vec<Branch>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalAnswer {
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionsBy {
    Model,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub label: String,
    pub steps: Vec<Step>,
}

impl TryFrom<serde_json::Map<String, serde_json::Value>> for Step {
    type Error = serde_json::Error;

    fn try_from(mut map: serde_json::Map<String, serde_json::Value>) -> Result<Self, Self::Error> {
        #[derive(Deserialize)]
        struct Fields {
            id: String,
            #[serde(default)]
            label: Option<String>,
            #[serde(flatten)]
            kind: StepKind,
        }
        map.entry("type").or_insert_with(|| "trait".into());
        let Fields { id, label, kind } = serde_json::from_value(map.into())?;
        Ok(Step { id, label, kind })
    }
}

impl Step {
    /// As in its JSON `type`.
    pub fn type_name(&self) -> &'static str {
        match self.kind {
            StepKind::Trait { .. } => "trait",
            StepKind::Approval { .. } => "approval",
            StepKind::Condition { .. } => "condition",
            StepKind::Loop { .. } => "loop",
            StepKind::Parallel { .. } => "parallel",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workflow {
    pub steps: Vec<Step>,
}

impl Workflow {
    /// Every Step, nested ones included, depth first in Workflow order.
    pub fn all_steps(&self) -> Vec<&Step> {
        fn walk<'a>(steps: &'a [Step], out: &mut Vec<&'a Step>) {
            for step in steps {
                out.push(step);
                match &step.kind {
                    StepKind::Loop { steps, .. } => walk(steps, out),
                    StepKind::Condition { branches, .. } | StepKind::Parallel { branches } => {
                        for branch in branches {
                            walk(&branch.steps, out);
                        }
                    }
                    StepKind::Trait { .. } | StepKind::Approval { .. } => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.steps, &mut out);
        out
    }

    /// The Trait IDs of the Trait Steps, each once, in Workflow order.
    pub fn trait_ids(&self) -> Vec<Uuid> {
        let mut ids = Vec::new();
        for step in self.all_steps() {
            if let StepKind::Trait { trait_id, .. } = step.kind {
                if !ids.contains(&trait_id) {
                    ids.push(trait_id);
                }
            }
        }
        ids
    }

    pub fn step(&self, id: &str) -> Option<&Step> {
        self.all_steps().into_iter().find(|s| s.id == id)
    }

    /// Whether running this Workflow asks the AI model for decisions or for questions.
    pub fn has_decisions(&self) -> bool {
        self.all_steps().iter().any(|s| {
            matches!(
                s.kind,
                StepKind::Condition { .. }
                    | StepKind::Loop { .. }
                    | StepKind::Approval {
                        questions_by: Some(QuestionsBy::Model),
                        ..
                    }
            )
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MiniMe {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub colors: MiniMeColors,
    pub avatar: MiniMeAvatar,
    pub group: MiniMeGroup,
    pub workflow: Workflow,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_flag: Option<String>,
}

/// What the UI needs to list and show a Mini-Me.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MiniMeSummary {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub colors: MiniMeColors,
    pub avatar: MiniMeAvatar,
    pub group: MiniMeGroup,
    pub built_in: bool,
}

/// What the UI needs to list, show and edit a Trait.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TraitSummary {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    /// The sidecar adapter that runs this Trait.
    pub adapter: String,
    pub instructions: Option<String>,
    pub built_in: bool,
    /// Whether it runs on the prompt adapter, the only kind a duplicate can be made of.
    pub prompt_based: bool,
    /// The Mini-Mes whose Workflows run it.
    pub used_by: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Library {
    pub(crate) traits: Vec<TraitDef>,
    pub(crate) mini_mes: Vec<MiniMe>,
    /// The IDs of the built-in definitions; every other entry is user-made.
    #[serde(skip)]
    built_in: Vec<Uuid>,
}

impl Library {
    /// Checked by this module's tests, so parsing cannot fail at run time.
    pub fn builtin() -> Self {
        let mut library: Self = serde_json::from_str(include_str!("../library/builtin.json"))
            .expect("library/builtin.json is valid");
        library.built_in = library.traits.iter().map(|t| t.id).collect();
        library
            .built_in
            .extend(library.mini_mes.iter().map(|m| m.id));
        debug_assert_eq!(library.problems(), Vec::<String>::new());
        library
    }

    pub fn is_built_in(&self, id: Uuid) -> bool {
        self.built_in.contains(&id)
    }

    pub fn mini_me(&self, id: Uuid) -> Option<&MiniMe> {
        self.mini_mes.iter().find(|m| m.id == id)
    }

    pub fn trait_def(&self, id: Uuid) -> Option<&TraitDef> {
        self.traits.iter().find(|t| t.id == id)
    }

    /// The definitions of the Traits a Workflow runs, each once, in Workflow order.
    pub fn workflow_traits(&self, workflow: &Workflow) -> Vec<&TraitDef> {
        workflow
            .trait_ids()
            .into_iter()
            .filter_map(|id| self.trait_def(id))
            .collect()
    }

    pub fn summaries(&self, on: &HashSet<String>) -> Vec<MiniMeSummary> {
        self.mini_mes
            .iter()
            .filter(|m| self.mini_me_visible(m, on))
            .map(|m| MiniMeSummary {
                id: m.id,
                name: m.name.clone(),
                description: m.description.clone(),
                colors: m.colors.clone(),
                avatar: m.avatar.clone(),
                group: m.group,
                built_in: self.is_built_in(m.id),
            })
            .collect()
    }

    pub(crate) fn mini_me_visible(&self, m: &MiniMe, on: &HashSet<String>) -> bool {
        flag_on(&m.feature_flag, on)
            && m.workflow.trait_ids().iter().all(|id| {
                self.trait_def(*id)
                    .is_none_or(|t| flag_on(&t.feature_flag, on))
            })
    }

    /// Every Trait except the placeholders, which no Mini-Me may run.
    pub fn trait_summaries(&self, on: &HashSet<String>) -> Vec<TraitSummary> {
        self.traits
            .iter()
            .filter(|t| t.adapter != "echo")
            .filter(|t| flag_on(&t.feature_flag, on))
            .map(|t| TraitSummary {
                id: t.id,
                name: t.name.clone(),
                description: t.description.clone(),
                icon: t.icon.clone(),
                adapter: t.adapter.clone(),
                instructions: t.instructions.clone(),
                built_in: self.is_built_in(t.id),
                prompt_based: t.adapter == PROMPT_ADAPTER,
                used_by: self
                    .mini_mes
                    .iter()
                    .filter(|m| {
                        self.mini_me_visible(m, on) && m.workflow.trait_ids().contains(&t.id)
                    })
                    .map(|m| m.id)
                    .collect(),
            })
            .collect()
    }

    /// Empty when the definitions are consistent.
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut ids: Vec<Uuid> = self.traits.iter().map(|t| t.id).collect();
        ids.extend(self.mini_mes.iter().map(|m| m.id));
        let count = ids.len();
        ids.sort();
        ids.dedup();
        if ids.len() != count {
            problems.push("two definitions share an ID".to_string());
        }
        for (i, t) in self.traits.iter().enumerate() {
            let title_case = t.name.split(' ').all(|word| {
                word.chars()
                    .next()
                    .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
            });
            if !title_case {
                problems.push(format!("Trait name {:?} is not in Title Case", t.name));
            }
            if self.traits[..i]
                .iter()
                .any(|other| same_name(&other.name, &t.name))
            {
                problems.push(format!("two Traits are named {:?}", t.name));
            }
            flag_problem("Trait", &t.name, &t.feature_flag, &mut problems);
            if !self.is_built_in(t.id) {
                if t.adapter != PROMPT_ADAPTER {
                    problems.push(format!(
                        "Trait {} is user-made and must run on prompt",
                        t.name
                    ));
                }
                if t.instructions
                    .as_deref()
                    .is_none_or(|i| i.trim().is_empty())
                {
                    problems.push(format!("Trait {} has no instructions", t.name));
                }
            }
        }
        for (i, m) in self.mini_mes.iter().enumerate() {
            if m.name.trim().is_empty() {
                problems.push("a Mini-Me has no name".to_string());
            } else if self.mini_mes[..i]
                .iter()
                .any(|other| same_name(&other.name, &m.name))
            {
                problems.push(format!("two Mini-Mes are named {:?}", m.name));
            }
            flag_problem("Mini-Me", &m.name, &m.feature_flag, &mut problems);
            // Routing chooses a Mini-Me by its description.
            if m.description.trim().is_empty() {
                problems.push(format!("{} has no description", m.name));
            }
            problems.extend(self.workflow_problems(m));
        }
        if self.mini_me(FALLBACK_MINI_ME).is_none() {
            problems.push("the fallback Mini-Me is missing".to_string());
        }
        problems
    }

    /// The problems with one Mini-Me's Workflow, each naming the Mini-Me and the Step.
    fn workflow_problems(&self, m: &MiniMe) -> Vec<String> {
        let mut problems = Vec::new();
        let steps = m.workflow.all_steps();
        if m.workflow.steps.is_empty() {
            problems.push(format!("{}'s Workflow has no Steps", m.name));
        }
        if !steps
            .iter()
            .any(|s| matches!(s.kind, StepKind::Trait { .. }))
        {
            problems.push(format!("{}'s Workflow has no Trait Step", m.name));
        }
        let mut seen: Vec<&str> = Vec::new();
        for step in &steps {
            let at = format!("{}'s Step {:?}", m.name, step.id);
            if step.id.trim().is_empty() || seen.contains(&step.id.as_str()) {
                problems.push(format!("{at}: Step IDs must be unique and not empty"));
            }
            seen.push(&step.id);
            if step.label.as_deref().is_some_and(|l| l.trim().is_empty()) {
                problems.push(format!("{at}: the label is empty"));
            }
            match &step.kind {
                StepKind::Trait { trait_id, .. } => match self.trait_def(*trait_id) {
                    None => problems.push(format!("{at} runs an unknown Trait {trait_id}")),
                    // Placeholder Traits run on `echo` until they are built, so no Mini-Me
                    // may offer them.
                    Some(t) if t.adapter == "echo" => {
                        problems.push(format!("{at} runs the placeholder Trait {}", t.name))
                    }
                    Some(_) => {}
                },
                StepKind::Approval {
                    prompt,
                    answer,
                    questions_by,
                } => {
                    if prompt.trim().is_empty() {
                        problems.push(format!("{at}: the prompt is empty"));
                    }
                    if questions_by.is_some() && answer.is_none() {
                        problems.push(format!(
                            "{at}: the AI model writes questions only for a written answer"
                        ));
                    }
                }
                StepKind::Loop {
                    question,
                    max_iterations,
                    steps,
                } => {
                    if question.trim().is_empty() {
                        problems.push(format!("{at}: the question is empty"));
                    }
                    if !(1..=10).contains(max_iterations) {
                        problems.push(format!("{at}: max_iterations must be from 1 to 10"));
                    }
                    if steps.is_empty() {
                        problems.push(format!("{at} has no Steps"));
                    }
                }
                StepKind::Condition { question, branches } => {
                    if question.trim().is_empty() {
                        problems.push(format!("{at}: the question is empty"));
                    }
                    problems.extend(branch_problems(&at, branches));
                }
                StepKind::Parallel { branches } => problems.extend(branch_problems(&at, branches)),
            }
        }
        problems
    }
}

/// Case-insensitive.
fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

fn flag_on(feature_flag: &Option<String>, on: &HashSet<String>) -> bool {
    feature_flag.as_deref().is_none_or(|id| on.contains(id))
}

fn flag_problem(kind: &str, name: &str, feature_flag: &Option<String>, problems: &mut Vec<String>) {
    if let Some(flag) = feature_flag {
        if !FEATURES.iter().any(|feature| feature.id == flag) {
            problems.push(format!(
                "{kind} {name} is gated by a feature flag the release does not carry: {flag}"
            ));
        }
    }
}

fn branch_problems(at: &str, branches: &[Branch]) -> Vec<String> {
    let mut problems = Vec::new();
    if branches.len() < 2 {
        problems.push(format!("{at} needs at least two branches"));
    }
    for (i, branch) in branches.iter().enumerate() {
        if branch.label.trim().is_empty() {
            problems.push(format!("{at}: a branch label is empty"));
        } else if branches[..i].iter().any(|b| b.label == branch.label) {
            problems.push(format!(
                "{at}: two branches are labelled {:?}",
                branch.label
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_library_has_no_problems() {
        assert_eq!(Library::builtin().problems(), Vec::<String>::new());
    }

    /// A valid user-made Trait named `name`.
    pub(crate) fn user_trait(name: &str) -> TraitDef {
        TraitDef {
            id: Uuid::now_v7(),
            name: name.into(),
            description: "Translates text.".into(),
            color: "oklch(0.8 0 0)".into(),
            icon: None,
            adapter: PROMPT_ADAPTER.into(),
            instructions: Some("Translate the message.".into()),
            feature_flag: None,
        }
    }

    const SCOUT: &str = "5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a06";
    const WONDER: &str = "5f0c8a2e-6d1b-4b7e-9a43-2c8e1f0d7a09";

    fn with_workflow(workflow: serde_json::Value) -> Library {
        let mut library = Library::builtin();
        library.mini_mes[0].workflow = serde_json::from_value(workflow).unwrap();
        library
    }

    #[test]
    fn broken_workflows_are_reported() {
        let unknown = with_workflow(serde_json::json!({ "steps": [
            { "id": "split", "type": "parallel", "branches": [
                { "label": "A", "steps": [{ "id": "a", "trait": SCOUT }] },
                { "label": "B", "steps": [{ "id": "b", "trait": Uuid::nil() }] } ] } ] }));
        assert!(
            unknown
                .problems()
                .iter()
                .any(|p| p.contains("Step \"b\" runs an unknown Trait"))
        );

        let duplicate = with_workflow(serde_json::json!({ "steps": [
            { "id": "scout", "trait": SCOUT }, { "id": "scout", "trait": WONDER } ] }));
        assert!(
            duplicate
                .problems()
                .iter()
                .any(|p| p.contains("must be unique"))
        );

        let endless = with_workflow(serde_json::json!({ "steps": [
            { "id": "again", "type": "loop", "question": "Again?", "max_iterations": 0,
              "steps": [{ "id": "scout", "trait": SCOUT }] } ] }));
        assert!(
            endless
                .problems()
                .iter()
                .any(|p| p.contains("max_iterations"))
        );

        let lonely = with_workflow(serde_json::json!({ "steps": [
            { "id": "pick", "type": "condition", "question": "Which?",
              "branches": [{ "label": "only", "steps": [{ "id": "scout", "trait": SCOUT }] }] } ] }));
        assert!(
            lonely
                .problems()
                .iter()
                .any(|p| p.contains("at least two branches"))
        );

        let ask = |fields: serde_json::Value| {
            let mut step = serde_json::json!({ "id": "ask", "type": "approval", "prompt": "Ask" });
            step.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            with_workflow(serde_json::json!({ "steps": [step, { "id": "scout", "trait": SCOUT }] }))
        };
        let written = ask(serde_json::json!({ "answer": "text", "questions_by": "model" }));
        assert_eq!(written.problems(), Vec::<String>::new());
        let unanswerable = ask(serde_json::json!({ "questions_by": "model" }));
        assert!(
            unanswerable
                .problems()
                .iter()
                .any(|p| p.contains("only for a written answer"))
        );

        let mut library = Library::builtin();
        library.traits[1].id = library.traits[0].id;
        library.traits[0].name = "summarize".into();
        library.mini_mes[0].workflow.steps.clear();
        let collect = library
            .traits
            .iter()
            .find(|t| t.name == "Collect Data")
            .unwrap()
            .id;
        library.mini_mes[1].workflow.steps[0].kind = StepKind::Trait { trait_id: collect };
        let problems = library.problems();
        assert!(problems.iter().any(|p| p.contains("share an ID")));
        assert!(problems.iter().any(|p| p.contains("Title Case")));
        assert!(problems.iter().any(|p| p.contains("has no Steps")));
        assert!(
            problems
                .iter()
                .any(|p| p.contains("placeholder Trait Collect Data"))
        );

        let mut library = Library::builtin();
        library.traits.push(user_trait("Plan Copy 2"));
        assert_eq!(library.problems(), Vec::<String>::new());

        library.traits.push(user_trait("translate text"));
        library.traits.push(user_trait("plan"));
        let mut skeptic = library
            .mini_mes
            .iter()
            .find(|m| m.name == "Skeptic")
            .unwrap()
            .clone();
        skeptic.id = Uuid::now_v7();
        skeptic.name = "skeptic".into();
        library.mini_mes.push(skeptic);
        let problems = library.problems();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("\"translate text\" is not in Title Case"))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("two Traits are named \"plan\""))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("two Mini-Mes are named \"skeptic\""))
        );

        let mut library = Library::builtin();
        let mut plot = user_trait("My Plot");
        plot.adapter = "data-plot".into();
        let mut empty = user_trait("Empty");
        empty.instructions = Some(" ".into());
        library.traits.extend([plot, empty]);
        let problems = library.problems();
        assert!(
            problems
                .iter()
                .any(|p| p.contains("My Plot is user-made and must run on prompt"))
        );
        assert!(
            problems
                .iter()
                .any(|p| p.contains("Empty has no instructions"))
        );
        // Built-in Traits on other adapters stay valid.
        assert_eq!(problems.len(), 2, "{problems:?}");
    }
}
