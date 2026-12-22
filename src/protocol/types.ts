// Mirrors src-tauri/src/protocol.rs; src-tauri/fixtures/events.json is checked by tests on
// both sides.

export type Uuid = string;

interface Origin {
  installation_id: Uuid;
  user_id: Uuid;
}

type AuthorKind = "user" | "mini_me" | "system";

export interface Author {
  kind: AuthorKind;
  id: string;
}

export type MessageStatus = "streaming" | "paused" | "complete" | "failed" | "cancelled";

export interface DocumentTemplate {
  id: string;
  name: string;
  description: string;
}

export interface AssetRef {
  id: Uuid;
  name: string;
  media_type: string;
  size_bytes: number;
}

/** `start` and `end` are UTF-16 code unit offsets, i.e. plain JavaScript string indices. */
export interface TextComponent {
  kind: "asset" | "mini_me";
  id: Uuid;
  label: string;
  start: number;
  end: number;
}

/** An Interactive Component below a reply's text. `preview`, what the UI shows, matches the
 * schema of `kind` at `version`; `text` stands in for it where the kind has no renderer. */
export interface Component {
  id: Uuid;
  kind: string;
  version: number;
  preview: unknown;
  text: string;
  /** The Asset holding the component's data; null for kinds with no file behind them. */
  source_asset_id?: Uuid | null;
  /** The user's answer, for kinds that ask for one; null until answered. */
  answer: unknown;
  /** Index in the reply's `steps` of the Trait Step run that added it; absent otherwise. */
  step_index?: number | null;
}

/** A Step of a reply's Workflow that has started. `output` is a Trait Step's text, a
 * condition's chosen branch, a loop's `repeat` or `stop`, or null. */
export interface MessageStep {
  step_id: string;
  type: "trait" | "approval" | "condition" | "loop" | "parallel";
  name: string;
  output: string | null;
  done: boolean;
}

type LogicKind = "action" | "assumption";

/** One plain-language action or assumption recorded while a Mini-Me produced a reply. */
export interface LogicEntry {
  kind: LogicKind;
  text: string;
  /** Editable follow-up draft for an assumption, when the Trait supplied one. */
  correction?: string | null;
  /** Components of the same reply this entry contributed to, or empty for reply-only logic. */
  component_ids: Uuid[];
  /** Index in the reply's `steps` of the Step run that recorded it; absent otherwise. */
  step_index?: number | null;
}

export interface Message {
  id: Uuid;
  author: Author;
  content: string;
  status: MessageStatus;
  reply_to: Uuid | null;
  attachments: AssetRef[];
  text_components: TextComponent[];
  components: Component[];
  steps: MessageStep[];
}

export interface ErrorInfo {
  code: string;
  message: string;
}

/** What a reply's producer is doing; `fraction` is from 0 to 1, or null when unknown. */
export interface Progress {
  label: string;
  fraction: number | null;
}

interface Envelope {
  id: Uuid;
  v: number;
  project_id: Uuid;
  conversation_id: Uuid;
  seq: number;
  ts: number;
  origin: Origin;
}

export type KnownEvent = Envelope &
  (
    | { type: "message.created"; payload: { message: Message } }
    | { type: "message.delta"; payload: { message_id: Uuid; text: string } }
    | { type: "message.progress"; payload: { message_id: Uuid } & Progress }
    | { type: "message.completed"; payload: { message_id: Uuid; content: string } }
    | { type: "message.failed"; payload: { message_id: Uuid; error: ErrorInfo } }
    | { type: "message.cancelled"; payload: { message_id: Uuid } }
    | { type: "message.paused"; payload: { message_id: Uuid } }
    | { type: "message.resumed"; payload: { message_id: Uuid } }
    | {
        type: "step.started";
        payload: {
          message_id: Uuid;
          step_id: string;
          type: MessageStep["type"];
          name: string;
        };
      }
    | {
        type: "step.completed";
        payload: { message_id: Uuid; step_id: string; output: string | null };
      }
    | {
        type: "component.answered";
        payload: { message_id: Uuid; component_id: Uuid; answer: unknown };
      }
    | { type: "attachment.added"; payload: { message_id: Uuid; asset: AssetRef } }
    | { type: "component.added"; payload: { message_id: Uuid; component: Component } }
    | { type: "logic.added"; payload: { message_id: Uuid; entry: LogicEntry } }
    | { type: "reaction.added"; payload: { message_id: Uuid; emoji: string; by: Author } }
    | { type: "reaction.removed"; payload: { message_id: Uuid; emoji: string; by: Author } }
  );

/** Jev's answer to one question: the option it chose and every option's probability. */
export interface JevAnswer {
  choice: string;
  confidence: number;
  probabilities: Record<string, number>;
}

/** A message's `jev` debug record. `asked` is null when no request reached Jev; `answers` is
 * null, and `error` set, when Jev did not answer. */
export interface JevRecord {
  /** What was sent to Jev: the state, and each question's instructions and option texts. */
  asked: {
    state: unknown;
    questions: Record<string, { instructions: string; options: Record<string, string> }>;
  } | null;
  answers: Record<string, JevAnswer> | null;
  error: ErrorInfo | null;
}

/** Any event on the wire, including types this version of the UI does not know. */
export type ProtocolEvent = Envelope & { type: string; payload: unknown };

type SidecarState = "starting" | "ready" | "restarting" | "stopped" | "incompatible";

export interface SidecarStatus {
  state: SidecarState;
  /** Human-readable explanation; set whenever `state` is not `ready`. */
  detail: string | null;
  protocol: number | null;
  sidecar_version: string | null;
}

/** An update to a newer published release, as tracked by the Rust core. */
export type UpdateStatus =
  | { state: "none" }
  /** `percent` is whole, 0 to 100, or null while the size is unknown. */
  | { state: "downloading"; version: string; percent: number | null }
  /** Downloaded and verified, waiting for a restart. */
  | { state: "ready"; version: string };

/** Error shape returned by every Rust command. */
export interface AppError {
  code: string;
  message: string;
}

/** The Project Overview, as the core builds it. */
export interface Overview {
  conversations: number;
  /** The latest activity of any Conversation; null without Conversations. */
  last_activity_at: number | null;
  summary: string | null;
  summary_at: number | null;
  featured: FeaturedOutput | null;
  /** Newest first. */
  outputs: OverviewOutput[];
}

/** The component featured on the Overview, with its data, and the reply it belongs to. */
interface FeaturedOutput {
  component: Component;
  author: Author;
  conversation_id: Uuid;
  message_id: Uuid;
}

/** Something a Conversation produced: a component other than an approval, or a file a
 * Mini-Me saved (`kind` is then `file` and `id` the Asset's). */
export interface OverviewOutput {
  kind: string;
  id: Uuid;
  title: string;
  author: Author;
  conversation_id: Uuid;
  conversation_title: string;
  message_id: Uuid;
  created_at: number;
}

/** A Conversation named in a listing, such as where a Project file is used. */
interface ConversationRef {
  id: Uuid;
  title: string;
}

/** Where an Asset downloaded from outside the Project came from. */
type AssetOrigin = {
  kind: "dataverse";
  /** The file's ID in CIP's Dataverse. */
  file_id: number;
  /** The dataset's persistent ID, such as `doi:10.21223/R694DO`. */
  dataset_id: string;
  title: string;
  url: string;
};

/** An Asset as the Project's Files screen lists it. */
export interface FileEntry extends AssetRef {
  /** `upload`: imported or started by the user; `generated`: made by the app, such as a
   * Mini-Me's output or an exported PDF; `dataverse`: downloaded from CIP's Dataverse. */
  source: "upload" | "generated" | "dataverse";
  /** Where a downloaded file came from; null for every other file. */
  origin: AssetOrigin | null;
  created_at: number;
  /** When its file last changed (Unix ms); null when the file is missing. */
  modified_at: number | null;
  /** Who added the Asset; null for a file whose author was never recorded. */
  added_by: Author | null;
  /** The Conversations that attach or reference the Asset, in the order it first appeared. */
  used_in: ConversationRef[];
  /** Undeleted ones only. */
  version_count: number;
  current_version: number;
  version_limit_due: boolean;
  /** True when this Asset has an entry in the Project's PDF library. */
  indexed?: boolean;
}

/** A PDF indexed in the Project's PDF library. */
export interface LibraryDocument {
  id: Uuid;
  asset_id: Uuid;
  asset_name: string;
  extracted_asset_id: Uuid | null;
  title: string;
  summary: string;
  tags: string[];
  source_url: string | null;
  doi: string | null;
  page_count: number | null;
  created_at: number;
  updated_at: number;
}

type VersionReason = "added" | "saved" | "replaced" | "changed_outside" | "restored";

export interface AssetVersion {
  id: Uuid;
  number: number;
  size_bytes: number;
  created_at: number;
  author: Author | null;
  reason: VersionReason;
  restored_from: number | null;
  name: string | null;
  /** True when deleted or when its stored content is missing from `assets/.versions/`. */
  deleted: boolean;
  current: boolean;
}

export interface AssetVersions {
  asset_id: Uuid;
  asset_name: string;
  /** Distinct undeleted stored content on disk, in bytes. */
  stored_bytes: number;
  limit_due: boolean;
  /** Newest first. */
  versions: AssetVersion[];
}

export interface StaleFileRead {
  message_id: Uuid;
  asset_id: Uuid;
  asset_name: string;
  version_id: Uuid;
  version_number: number;
}

/** A search of CIP Dataverse's datasets: keywords, optional years of publication, and how
 * many matching datasets come before the page. */
export interface DataverseSearch {
  query: string;
  from_year: number | null;
  to_year: number | null;
  start: number;
}

/** A dataset in CIP's Dataverse. */
export interface Dataset {
  /** Its persistent ID, such as `doi:10.21223/R694DO`. */
  id: string;
  title: string;
  authors: string[];
  year: number | null;
  url: string;
  description: string;
  /** How many files it has. */
  files: number;
}

/** A page of CIP Dataverse's datasets, with how many match on every page. */
export interface DataversePage {
  total: number;
  datasets: Dataset[];
}

/** A file of a Dataverse dataset, with the Asset it already is in the Project, if any. */
export interface DatasetFile {
  id: number;
  name: string;
  media_type: string;
  size_bytes: number;
  restricted: boolean;
  asset: AssetRef | null;
}

/** What became of one file of a download: the Asset it is now, a taken name, or why it failed. */
export interface Downloaded {
  file_id: number;
  asset?: AssetRef;
  taken?: TakenName;
  error?: string;
}

export interface TakenName {
  pending_id: Uuid;
  name: string;
}

export interface Imported {
  assets: AssetRef[];
  taken: TakenName[];
}

export type TakenChoice = "replace" | "keep_both" | "cancel";

/** A comment thread on a document passage: a Conversation shown only in the document view.
 * `start`/`end` are UTF-16 offsets in the source; `quote` is the passage when last anchored. */
export interface CommentThread {
  conversation_id: Uuid;
  asset_id: Uuid;
  start: number;
  end: number;
  quote: string;
  resolved: boolean;
  created_at: number;
  /** How many comments and replies the thread holds. */
  comments: number;
}

/** A waiting suggestion to replace a document's passage with `text`. `start`/`end` are UTF-16
 * offsets in the source; `quote` is the passage when last saved, `base` when suggested. */
export interface Suggestion {
  id: Uuid;
  asset_id: Uuid;
  start: number;
  end: number;
  quote: string;
  base: string;
  text: string;
  author: Author;
  created_at: number;
}

/** A document after a suggestion was accepted, with its threads and suggestions anchored anew. */
export interface AcceptedSuggestion {
  text: string;
  threads: CommentThread[];
  suggestions: Suggestion[];
}

/** Where a thread's or suggestion's passage is now: UTF-16 offsets in the document's source. */
export interface Anchor {
  id: Uuid;
  start: number;
  end: number;
}

export interface Anchors {
  threads: Anchor[];
  suggestions: Anchor[];
}

/** A document as the document view opens it. */
export interface OpenedDocument {
  text: string;
  /** When its file last changed (Unix ms); null when that cannot be read. */
  modified_at: number | null;
}

export interface ProjectSummary {
  id: Uuid;
  name: string;
  created_at: number;
}

/** What a Conversation's latest reply is doing, and which Mini-Me is doing it. Only a running
 * reply and one paused at an approval have a status. */
export interface ConversationStatus {
  kind: "running" | "needs_approval";
  mini_me: { id: Uuid; name: string };
}

export interface ConversationSummary {
  id: Uuid;
  title: string;
  created_at: number;
  last_activity_at: number;
  status: ConversationStatus | null;
}

export interface SendMessageInput {
  content: string;
  attachments: Uuid[];
  text_components: TextComponent[];
}

export interface MiniMeColors {
  tint: string;
  solid: string;
  ink: string;
}

/** Which heading the `@` list shows a Mini-Me under. */
export type MiniMeGroup = "thinking" | "literature" | "data";

/** The part a Mini-Me's avatar draws for each layer, by layer name and part file id. */
export type MiniMeAvatar = Record<string, string>;

/** A Mini-Me as the UI lists and shows it. */
export interface MiniMe {
  id: Uuid;
  name: string;
  description: string;
  colors: MiniMeColors;
  avatar: MiniMeAvatar;
  group: MiniMeGroup;
  built_in: boolean;
}

export type ApprovalAnswer = { approved: boolean } | { text: string } | { skipped: true };

/** A node of a Workflow: a Trait Step or a control Step. */
export type WorkflowStep = { id: string; label?: string } & (
  | { type: "trait"; trait: Uuid }
  | { type: "approval"; prompt: string; answer?: "text"; questions_by?: "model" }
  | { type: "condition"; question: string; branches: WorkflowBranch[] }
  | { type: "loop"; question: string; max_iterations: number; steps: WorkflowStep[] }
  | { type: "parallel"; branches: WorkflowBranch[] }
);

export interface WorkflowBranch {
  label: string;
  steps: WorkflowStep[];
}

/** A Mini-Me with its Workflow, as its editor shows and saves it. */
export interface MiniMeDefinition extends MiniMe {
  workflow: { steps: WorkflowStep[] };
}

/** A Trait as the Library lists and edits it. */
export interface TraitSummary {
  id: Uuid;
  name: string;
  description: string;
  icon: string | null;
  /** The sidecar adapter that runs it. */
  adapter: string;
  instructions: string | null;
  built_in: boolean;
  /** Whether it runs on its instructions; only such Traits can be duplicated. */
  prompt_based: boolean;
  /** The Mini-Mes whose Workflows run it. */
  used_by: Uuid[];
}

/** What a user edits of a Trait; a nil `id` creates a new one. */
export interface TraitDraft {
  id: Uuid;
  name: string;
  description: string;
  icon: string | null;
  instructions: string;
}

/** A user-made entry of `library.json` left out because it breaks a rule. */
interface SkippedEntry {
  kind: "trait" | "mini_me";
  name: string | null;
  problems: string[];
}

export interface LibraryView {
  mini_mes: MiniMe[];
  traits: TraitSummary[];
  skipped: SkippedEntry[];
  /** Why `library.json` could not be read; user-made definitions cannot change then. */
  unreadable: string | null;
}

export interface SavedDefinition {
  id: Uuid;
  library: LibraryView;
}

export type ProviderId = "openai" | "anthropic" | "google" | "openrouter" | "custom";

export type ApiFormat = "openai" | "anthropic";

/** Kept while another provider is chosen. */
export interface ModelInfo {
  id: string;
  name: string;
}

export interface CustomEndpoint {
  endpoint: string;
  api_format: ApiFormat;
}

/** Every key the keychain can hold: the AI providers, Typesafe (routing) and Dataverse. */
export type KeyAccount = ProviderId | "typesafe" | "dataverse";

/** A reply paused at an approval, in any Project. */
export interface PausedApproval {
  project_id: Uuid;
  project_name: string;
  conversation_id: Uuid;
  conversation_title: string;
  message_id: Uuid;
  mini_me: { id: Uuid; name: string };
  prompt: string;
  /** Unix ms. */
  paused_at: number;
}

/** What a Project's card on Home shows beyond its name. */
export interface ProjectActivity {
  project_id: Uuid;
  /** Unix ms of the latest activity in its Conversations; null without Conversations. */
  last_activity_at: number | null;
  /** The Mini-Mes that replied in it, the latest to reply first; at most four. */
  mini_mes: Uuid[];
  /** The Overview's summary as stored, with names marked as `[name]()`. */
  summary: string | null;
}

/** What arrives while Scribe drafts a document: some text, or the draft's end. */
export type DraftEvent =
  { type: "delta"; text: string } | { type: "done" } | { type: "error"; error: ErrorInfo };

/** A reply whose Mini-Me run is in flight, in any Project. */
export interface RunningReply {
  project_id: Uuid;
  conversation_id: Uuid;
  conversation_title: string;
  message_id: Uuid;
  mini_me: { id: Uuid; name: string };
}

export type CodeApproval = "ask" | "automatic";

/** How Home looks, from the app's settings. */
export interface HomeSettings {
  /** Whether the Mini-Mes appear on Home on their own. */
  show_mini_mes: boolean;
}

export interface FilesSettings {
  version_limit: number;
  min_version_limit: number;
}

type Trouble = "unconfigured" | "insecure" | "keychain" | "offline" | "unwritable" | "unanswerable";

export interface UsageSharing {
  share_usage_data: boolean;
  /** CIP revoked this installation, so turning the switch on shares nothing. */
  unavailable: boolean;
  identity: Uuid | null;
  trouble: Trouble | null;
}

/** A listed feature flag: an experimental feature with its switch. */
interface FeatureFlag {
  id: string;
  name: string;
  description: string;
  on: boolean;
}

export interface FeatureFlags {
  flags: FeatureFlag[];
  entering_ids: boolean;
}

/** The app-wide profile in `user-profile.json`. */
export interface UserProfile {
  name: string | null;
  /** Why the profile file could not be read; while set, saving is refused. */
  unreadable: string | null;
}

/** The AI and routing settings. Saved keys are only named, never sent to the UI. */
export interface AiSettings {
  provider: ProviderId;
  model: string;
  custom: CustomEndpoint;
  saved_keys: KeyAccount[];
  providers: { id: ProviderId; name: string }[];
  accounts: { id: KeyAccount; name: string }[];
  /** Below this confidence in Jev's choice, the user is asked to mention a Mini-Me; 0 to 1. */
  threshold: number;
  show_debug: boolean;
}

/** The third-party software a release build ships (`scripts/third-party.mjs`). */
export interface ThirdParty {
  /** Each distinct license or notice text once; components refer to them by index. */
  texts: string[];
  /** Sorted by part, then name. */
  components: ThirdPartyComponent[];
}

export interface ThirdPartyComponent {
  /** Which part of the app ships it: the Rust core, the interface, the AI runtime, or the
   * document templates. */
  part: "core" | "interface" | "runtime" | "templates";
  name: string;
  version: string;
  license: string;
  repository: string | null;
  texts: number[];
}

/** One message of a model call's input, as a reply's debug record holds it. */
export interface DebugMessage {
  role: string;
  /** Text, or the provider's content blocks. */
  content: unknown;
  tool_calls?: { name: string; args: unknown; id?: string }[];
  tool_call_id?: string;
}

/** A model call of a reply. */
export interface ModelCallRecord {
  type: "model_call";
  id: string;
  step: string;
  /** null for a Workflow decision. */
  trait: string | null;
  /** The model call whose whole input this call's input starts with; `messages` then holds
   * only the messages after it. */
  continues: string | null;
  messages: DebugMessage[];
  provider: string;
  model: string;
  duration_ms: number;
  tokens_in: number | null;
  tokens_out: number | null;
}

/** A tool a model called, asked for by model call `call`, with the result the model got. */
export interface ToolCallRecord {
  type: "tool_call";
  call: string | null;
  name: string;
  args: unknown;
  result: string;
}

export type ReplyRecord = ModelCallRecord | ToolCallRecord;

/** What the app knows about the user's Quarto, which documents are edited and rendered with. */
export interface QuartoStatus {
  state: "found" | "missing" | "too_old" | "broken";
  version: string | null;
  /** The program in use, or the location the user chose when it cannot be run. */
  path: string | null;
  /** Whether `path` is the location the user chose in Settings, not one the app found. */
  chosen: boolean;
  /** The oldest version the app renders with, such as "1.10". */
  minimum: string;
  install_url: string;
}

/** The Ai2 account Asta's services sign in with. */
export type Ai2Status =
  | { state: "signed_out"; error: string | null }
  /** Waiting for the user to confirm `user_code` on Ai2's sign-in page. */
  | { state: "pending"; user_code: string; verification_uri: string }
  | { state: "signed_in"; email: string | null };
