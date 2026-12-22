# trait-execution Delta Specification

## ADDED Requirements

### Requirement: Explain Trait
The Trait library SHALL contain *Explain*, run by the `prompt` adapter, with instructions to
explain unfamiliar terms and methods in the language of the message at the depth requested: plain
language without jargon (with a brief analogy and common misconception) by default, and worked
examples or step-by-step technical derivations with LaTeX when asked. It uses referenced files,
components, and Conversation history for follow-ups, and asks for a term when none is given.

#### Scenario: Plain-language term explanation
- **WHEN** the user sends `@Explainer what is empirical Bayes shrinkage?`
- **THEN** Explainer streams a concise plain-language explanation without jargon, with a brief
  analogy and a common misconception, in the user's language

#### Scenario: On-demand step-by-step technical derivation
- **WHEN** the user sends `@Explainer explain the matrix algebra of X^T W X step by step`
- **THEN** Explainer streams the step-by-step algebraic derivation with LaTeX math directly,
  without spending tokens on an unrequested basic summary

#### Scenario: Follow-up drill-down on an earlier step
- **WHEN** the user follows up asking for a worked 2x2 numeric example of step 2 from an earlier
  reply
- **THEN** Explainer uses the Conversation history to walk through step 2 with a concrete 2x2
  example without repeating unrelated steps

#### Scenario: Nothing to explain
- **WHEN** the message holds no term, concept, or question to explain
- **THEN** Explainer asks in one sentence what term or concept the user wants explained
