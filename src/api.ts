import { Channel, invoke } from "@tauri-apps/api/core";
import type { OpenedConversation } from "./protocol/eventStore";
import type {
  ApprovalAnswer,
  AppError,
  Ai2Status,
  AcceptedSuggestion,
  AiSettings,
  CustomEndpoint,
  ModelInfo,
  Anchors,
  CommentThread,
  AssetRef,
  AssetVersions,
  Dataset,
  DatasetFile,
  DocumentTemplate,
  DataversePage,
  DataverseSearch,
  Downloaded,
  Imported,
  TakenChoice,
  KeyAccount,
  ConversationSummary,
  DraftEvent,
  LibraryDocument,
  LibraryView,
  FileEntry,
  FilesSettings,
  FeatureFlags,
  CodeApproval,
  HomeSettings,
  Message,
  MessageStatus,
  MiniMe,
  MiniMeDefinition,
  OpenedDocument,
  QuartoStatus,
  ThirdParty,
  UsageSharing,
  Overview,
  PausedApproval,
  ProjectSummary,
  ProtocolEvent,
  ProviderId,
  ProjectActivity,
  RunningReply,
  SavedDefinition,
  SendMessageInput,
  SidecarStatus,
  StaleFileRead,
  Suggestion,
  TraitDraft,
  UpdateStatus,
  UserProfile,
  Uuid,
} from "./protocol/types";

export const api = {
  listProjects: () => invoke<ProjectSummary[]>("list_projects"),
  createProject: (name: string) => invoke<ProjectSummary>("create_project", { name }),
  openProject: (project_id: Uuid) => invoke<ProjectSummary>("open_project", { project_id }),

  listConversations: (project_id: Uuid) =>
    invoke<ConversationSummary[]>("list_conversations", { project_id }),
  createConversation: (project_id: Uuid) =>
    invoke<ConversationSummary>("create_conversation", { project_id }),

  /** The Conversation as stored, and a subscription that sends `onEvents` every event
   * persisted after it, in batches. A batch can arrive before the returned state. */
  openConversation: (
    project_id: Uuid,
    conversation_id: Uuid,
    onEvents: (events: ProtocolEvent[]) => void,
  ) => {
    const on_events = new Channel<ProtocolEvent[]>();
    on_events.onmessage = onEvents;
    return invoke<OpenedConversation>("open_conversation", {
      project_id,
      conversation_id,
      on_events,
    });
  },
  unsubscribeConversation: (project_id: Uuid, subscription_id: Uuid) =>
    invoke<void>("unsubscribe_conversation", { project_id, subscription_id }),
  /** Ends every Conversation subscription, including those of a view before a reload. */
  resetSubscriptions: () => invoke<void>("reset_subscriptions"),

  sendMessage: (project_id: Uuid, conversation_id: Uuid, input: SendMessageInput) =>
    invoke<Message>("send_message", { project_id, conversation_id, input }),
  stopReply: (project_id: Uuid, conversation_id: Uuid) =>
    invoke<void>("stop_reply", { project_id, conversation_id }),
  /** Answers the approval a paused reply waits for; every answer but a rejection resumes its
   * Workflow. */
  answerApproval: (
    project_id: Uuid,
    message_id: Uuid,
    component_id: Uuid,
    answer: ApprovalAnswer,
  ) => invoke<void>("answer_approval", { project_id, message_id, component_id, answer }),
  answerCodeRun: (project_id: Uuid, message_id: Uuid, component_id: Uuid, approved: boolean) =>
    invoke<void>("answer_code_run", { project_id, message_id, component_id, approved }),
  /** Every reply paused at an approval, across all Projects, newest first. */
  listPausedApprovals: () => invoke<PausedApproval[]>("list_paused_approvals"),
  /** The status of a message; null once it no longer exists. */
  getMessageStatus: (project_id: Uuid, message_id: Uuid) =>
    invoke<MessageStatus | null>("get_message_status", { project_id, message_id }),
  /** The most recently active Conversations across all Projects, newest first. */
  listProjectActivity: () => invoke<ProjectActivity[]>("list_project_activity"),

  /** Opens the native file picker; resolves with the imported Assets and the taken names. */
  importAssets: (project_id: Uuid) => invoke<Imported>("import_assets", { project_id }),
  resolveImport: (project_id: Uuid, pending_id: Uuid, choice: TakenChoice) =>
    invoke<AssetRef | null>("resolve_import", { project_id, pending_id, choice }),
  relinkAsset: (project_id: Uuid, asset_id: Uuid) =>
    invoke<AssetRef | null>("relink_asset", { project_id, asset_id }),
  listAssets: (project_id: Uuid, query: string) =>
    invoke<AssetRef[]>("list_assets", { project_id, query }),
  /** Imports an image pasted into the composer, sent as raw bytes. */
  importPastedImage: (project_id: Uuid, image: File) =>
    image.arrayBuffer().then((bytes) =>
      invoke<AssetRef>("import_pasted_image", new Uint8Array(bytes), {
        headers: {
          "project-id": project_id,
          "media-type": image.type,
          name: encodeURIComponent(image.name),
        },
      }),
    ),
  /** Imports files dropped on the window; the core accepts only the paths of the latest drop. */
  importDropped: (project_id: Uuid, paths: string[]) =>
    invoke<Imported>("import_dropped", { project_id, paths }),
  /** The bytes of a PNG, JPEG, GIF, WebP or SVG Asset, to draw it. */
  readImageAsset: (project_id: Uuid, asset_id: Uuid) =>
    invoke<ArrayBuffer>("read_image_asset", { project_id, asset_id }),
  getOverview: (project_id: Uuid) => invoke<Overview>("get_overview", { project_id }),
  /** Features a chart, table or image on the Overview; `null` clears it. */
  featureComponent: (project_id: Uuid, component_id: Uuid | null) =>
    invoke<void>("feature_component", { project_id, component_id }),
  /** Asks the model chosen in Settings for a new summary; resolves with the updated Overview. */
  updateOverviewSummary: (project_id: Uuid) =>
    invoke<Overview>("update_overview_summary", { project_id }),
  /** Every Asset of the Project, newest first, with who added it and where it is used. */
  listProjectFiles: (project_id: Uuid) => invoke<FileEntry[]>("list_project_files", { project_id }),
  /** Every PDF indexed in the Project's PDF library, newest first. */
  listLibraryDocuments: (project_id: Uuid) =>
    invoke<LibraryDocument[]>("list_library_documents", { project_id }),
  assetVersions: (project_id: Uuid, asset_id: Uuid) =>
    invoke<AssetVersions>("asset_versions", { project_id, asset_id }),
  openAssetVersion: (project_id: Uuid, asset_id: Uuid, version_id: Uuid) =>
    invoke<void>("open_asset_version", { project_id, asset_id, version_id }),
  restoreAssetVersion: (project_id: Uuid, asset_id: Uuid, version_id: Uuid) =>
    invoke<AssetVersions>("restore_asset_version", { project_id, asset_id, version_id }),
  deleteAssetVersion: (project_id: Uuid, asset_id: Uuid, version_id: Uuid) =>
    invoke<AssetVersions>("delete_asset_version", { project_id, asset_id, version_id }),
  deleteOlderAssetVersions: (project_id: Uuid, asset_id: Uuid) =>
    invoke<AssetVersions>("delete_older_asset_versions", { project_id, asset_id }),
  keepAssetVersions: (project_id: Uuid, asset_id: Uuid) =>
    invoke<AssetVersions>("keep_asset_versions", { project_id, asset_id }),
  /** Sets the version's name (up to 60 characters); an empty string removes it. */
  nameAssetVersion: (project_id: Uuid, asset_id: Uuid, version_id: Uuid, name: string) =>
    invoke<AssetVersions>("name_asset_version", { project_id, asset_id, version_id, name }),
  /** Files read by replies in `conversation_id` whose content differs from the current version. */
  conversationFileVersions: (project_id: Uuid, conversation_id: Uuid) =>
    invoke<StaleFileRead[]>("conversation_file_versions", { project_id, conversation_id }),
  openAsset: (project_id: Uuid, asset_id: Uuid) =>
    invoke<void>("open_asset", { project_id, asset_id }),
  /** A page of CIP Dataverse's datasets matching `search`. */
  dataverseSearch: (search: DataverseSearch) =>
    invoke<DataversePage>("dataverse_search", { search }),
  /** A dataset's files, with the Asset each already is in the Project. */
  dataverseFiles: (project_id: Uuid, dataset_id: string) =>
    invoke<DatasetFile[]>("dataverse_files", { project_id, dataset_id }),
  /** Downloads `files` of `dataset` into the Project's Files, one at a time. */
  dataverseDownload: (project_id: Uuid, dataset: Dataset, files: { id: number; name: string }[]) =>
    invoke<Downloaded[]>("dataverse_download", { project_id, dataset, files }),
  /** Creates an empty `.qmd` document titled `title`, with the user's name as author. */
  listDocumentTemplates: () => invoke<DocumentTemplate[]>("list_document_templates"),
  createDocument: (project_id: Uuid, title: string, template: string | null, with_body: boolean) =>
    invoke<AssetRef>("create_document", { project_id, title, template, with_body }),
  saveChartSvg: (project_id: Uuid, title: string, svg: string) =>
    invoke<AssetRef>("save_chart_svg", { project_id, title, svg }),
  saveRunCode: (project_id: Uuid, code: string) =>
    invoke<AssetRef>("save_run_code", { project_id, code }),
  readDocument: (project_id: Uuid, asset_id: Uuid) =>
    invoke<OpenedDocument>("read_document", { project_id, asset_id }),
  /** Saves the document's text and anchors; records a version when `record_version` is true. */
  saveDocument: (
    project_id: Uuid,
    asset_id: Uuid,
    text: string,
    anchors: Anchors = { threads: [], suggestions: [] },
    record_version = false,
  ) => invoke<void>("save_document", { project_id, asset_id, text, anchors, record_version }),
  /** Starts a comment thread on `start..end` of a document's source, which reads `quote`. Its
   * comments go through `sendMessage` on the thread's `conversation_id`. */
  createThread: (project_id: Uuid, asset_id: Uuid, start: number, end: number, quote: string) =>
    invoke<CommentThread>("create_thread", { project_id, asset_id, start, end, quote }),
  listThreads: (project_id: Uuid, asset_id: Uuid) =>
    invoke<CommentThread[]>("list_threads", { project_id, asset_id }),
  setThreadResolved: (project_id: Uuid, thread_id: Uuid, resolved: boolean) =>
    invoke<void>("set_thread_resolved", { project_id, thread_id, resolved }),
  /** Stops the thread's running reply, if any, then deletes the thread. */
  deleteThread: (project_id: Uuid, thread_id: Uuid) =>
    invoke<void>("delete_thread", { project_id, thread_id }),
  /** The document's waiting suggestions. */
  listSuggestions: (project_id: Uuid, asset_id: Uuid) =>
    invoke<Suggestion[]>("list_suggestions", { project_id, asset_id }),
  /** Applies a suggestion to the saved document; fails with `suggestion_conflict` when the
   * user's edits and the suggestion change the same words, or `suggestion_detached` when its
   * passage is gone. */
  acceptSuggestion: (project_id: Uuid, suggestion_id: Uuid) =>
    invoke<AcceptedSuggestion>("accept_suggestion", { project_id, suggestion_id }),
  discardSuggestion: (project_id: Uuid, suggestion_id: Uuid) =>
    invoke<void>("discard_suggestion", { project_id, suggestion_id }),
  /** Drafts the new document `asset_id` from a Conversation, calling `onEvent` as text arrives.
   * Resolves once the draft has ended and is saved; rejects with why it stopped early. */
  draftDocument: (
    project_id: Uuid,
    asset_id: Uuid,
    conversation_id: Uuid,
    draft_id: Uuid,
    onEvent: (event: DraftEvent) => void,
  ) => {
    const on_event = new Channel<DraftEvent>();
    on_event.onmessage = onEvent;
    return invoke<void>("draft_document", {
      project_id,
      asset_id,
      conversation_id,
      draft_id,
      on_event,
    });
  },
  stopDraft: (draft_id: Uuid) => invoke<void>("stop_draft", { draft_id }),
  /** Renders `source` with Quarto, one SVG per page; it can use the Project files it names. */
  previewDocument: (project_id: Uuid, source: string) =>
    invoke<string[]>("preview_document", { project_id, source }),
  /** Names a new Conversation after its first message and returns the title, or null when it was
   * not named: already titled, no AI model set, or the model could not answer. */
  nameConversation: (project_id: Uuid, conversation_id: Uuid) =>
    invoke<string | null>("name_conversation", { project_id, conversation_id }),
  renameConversation: (project_id: Uuid, conversation_id: Uuid, title: string) =>
    invoke<void>("rename_conversation", { project_id, conversation_id, title }),
  /** Stops the Conversation's running reply, then removes it with its messages. */
  deleteConversation: (project_id: Uuid, conversation_id: Uuid) =>
    invoke<void>("delete_conversation", { project_id, conversation_id }),
  /** Only the Project's name changes, never its folder. */
  renameProject: (project_id: Uuid, name: string) =>
    invoke<ProjectSummary>("rename_project", { project_id, name }),
  /** Removes the Project and its folder for good. */
  deleteProject: (project_id: Uuid) => invoke<void>("delete_project", { project_id }),
  /** Renames a file, keeping its extension. */
  renameAsset: (project_id: Uuid, asset_id: Uuid, name: string) =>
    invoke<AssetRef>("rename_asset", { project_id, asset_id, name }),
  duplicateAsset: (project_id: Uuid, asset_id: Uuid) =>
    invoke<AssetRef>("duplicate_asset", { project_id, asset_id }),
  deleteAsset: (project_id: Uuid, asset_id: Uuid) =>
    invoke<void>("delete_asset", { project_id, asset_id }),
  /** A message's debug records of `kind`, in the order they were written. */
  getDebugRecords: <T>(project_id: Uuid, message_id: Uuid, kind: string) =>
    invoke<T[]>("get_debug_records", { project_id, message_id, kind }),
  /** Saves `csv` as a Project file named after `title`. */
  saveTableCsv: (project_id: Uuid, title: string, csv: string) =>
    invoke<AssetRef>("save_table_csv", { project_id, title, csv }),
  /** Shows the file in the system's file manager. */
  revealAsset: (project_id: Uuid, asset_id: Uuid) =>
    invoke<void>("reveal_asset", { project_id, asset_id }),
  /** Whether Quarto is usable, its version and path, as last looked up; see `recheckQuarto`. */
  quartoStatus: () => invoke<QuartoStatus>("quarto_status"),
  /** Looks for Quarto again, as when it was installed after the app started. */
  recheckQuarto: () => invoke<QuartoStatus>("recheck_quarto"),
  /** Sets the Quarto program to use, or clears it with null so the app looks for one. */
  setQuartoPath: (path: string | null) => invoke<QuartoStatus>("set_quarto_path", { path }),
  /** Saves the document as a PDF Asset named after it, and returns that Asset. */
  exportDocumentPdf: (project_id: Uuid, asset_id: Uuid) =>
    invoke<AssetRef>("export_document_pdf", { project_id, asset_id }),

  /** Calls `onChange` with the running replies, then with the whole list on every change. */
  subscribeRunningReplies: (onChange: (running: RunningReply[]) => void) => {
    const on_change = new Channel<RunningReply[]>();
    on_change.onmessage = onChange;
    return invoke<void>("subscribe_running_replies", { on_change });
  },
  /** Calls `onStatus` with the current sidecar status, then with every change. */
  subscribeSidecarStatus: (onStatus: (status: SidecarStatus) => void) => {
    const on_status = new Channel<SidecarStatus>();
    on_status.onmessage = onStatus;
    return invoke<void>("subscribe_sidecar_status", { on_status });
  },
  /** Why Mini-Mes are not chosen automatically, or null while Jev chooses them. */
  subscribeRoutingWarning: (onWarning: (warning: string | null) => void) => {
    const on_warning = new Channel<string | null>();
    on_warning.onmessage = onWarning;
    return invoke<void>("subscribe_routing_warning", { on_warning });
  },
  restartSidecar: () => invoke<void>("restart_sidecar"),

  listMiniMes: () => invoke<MiniMe[]>("list_mini_mes"),
  listLibrary: () => invoke<LibraryView>("list_library"),
  getMiniMe: (id: Uuid) => invoke<MiniMeDefinition>("get_mini_me", { id }),
  /** Creates the Mini-Me when its `id` is nil, else replaces it. */
  saveMiniMe: (miniMe: MiniMeDefinition) =>
    invoke<SavedDefinition>("save_mini_me", { mini_me: miniMe }),
  saveTrait: (draft: TraitDraft) => invoke<SavedDefinition>("save_trait", { draft }),
  deleteMiniMe: (id: Uuid) => invoke<LibraryView>("delete_mini_me", { id }),
  deleteTrait: (id: Uuid) => invoke<LibraryView>("delete_trait", { id }),

  getUserProfile: () => invoke<UserProfile>("get_user_profile"),
  /** Saves the trimmed name; an empty name clears it. */
  saveUserName: (name: string) => invoke<UserProfile>("save_user_name", { name }),

  getAiSettings: () => invoke<AiSettings>("get_ai_settings"),
  setAiModel: (provider: ProviderId, model: string, custom: CustomEndpoint) =>
    invoke<void>("set_ai_model", { provider, model, ...custom }),
  /** Tries one small request that needs a tool call; fails with why the model did not pass. */
  testModel: (provider: ProviderId, model: string, custom: CustomEndpoint) =>
    invoke<void>("test_model", { provider, model, ...custom }),
  listModels: (provider: ProviderId, custom: CustomEndpoint) =>
    invoke<ModelInfo[]>("list_models", { provider, ...custom }),
  /** Stores the key in the OS keychain; it is never sent back to the UI. */
  saveApiKey: (provider: KeyAccount, key: string) =>
    invoke<void>("save_api_key", { provider, key }),
  removeApiKey: (provider: KeyAccount) => invoke<void>("remove_api_key", { provider }),
  setRoutingThreshold: (threshold: number) => invoke<void>("set_routing_threshold", { threshold }),
  setShowDebug: (show: boolean) => invoke<void>("set_show_debug", { show }),
  /** Deletes every debug record of the Project. */
  clearDebugRecords: (project_id: Uuid) => invoke<void>("clear_debug_records", { project_id }),
  /** Opens the sidecar log in the system's default app for it. */
  openSidecarLog: () => invoke<void>("open_sidecar_log"),
  saveFileAs: async (name: string, file: Blob) =>
    invoke<void>("save_file_as", {
      name,
      bytes: Array.from(new Uint8Array(await file.arrayBuffer())),
    }),
  /** The third-party software this build ships; null in a build without it, such as dev. */
  getThirdParty: () => invoke<ThirdParty | null>("get_third_party"),
  /** Whether to open What's new now; true once after the app updated, never in Mini-Me Canary. */
  takeWhatsNew: () => invoke<boolean>("take_whats_new"),
  getOnboardingDue: () => invoke<boolean>("get_onboarding_due"),
  finishOnboarding: () => invoke<void>("finish_onboarding"),
  /** Whether developer options are shown: on in Mini-Me Canary and off in Mini-Me until set. */
  getDeveloperMode: () => invoke<boolean>("get_developer_mode"),
  setDeveloperMode: (on: boolean) => invoke<void>("set_developer_mode", { on }),
  getUsageSharing: () => invoke<UsageSharing>("get_usage_sharing"),
  setShareUsageData: (on: boolean) => invoke<UsageSharing>("set_share_usage_data", { on }),
  listFeatureFlags: () => invoke<FeatureFlags>("list_feature_flags"),
  /** Lists the flag `id` names, switched on; fails with the code `wrong_id` when it is none. */
  addFeatureFlag: (id: string) => invoke<void>("add_feature_flag", { id }),
  setFeatureFlag: (id: string, on: boolean) => invoke<void>("set_feature_flag", { id, on }),
  getHomeSettings: () => invoke<HomeSettings>("get_home_settings"),
  setShowHomeMiniMes: (show: boolean) => invoke<void>("set_show_home_mini_mes", { show }),
  getCodeApproval: () => invoke<CodeApproval>("get_code_approval"),
  setCodeApproval: (approval: CodeApproval) => invoke<void>("set_code_approval", { approval }),
  getFilesSettings: () => invoke<FilesSettings>("get_files_settings"),
  setVersionLimit: (limit: number) => invoke<FilesSettings>("set_version_limit", { limit }),

  /** Opens Ai2's sign-in page; the status then turns `pending` and later `signed_in`. */
  ai2StartSignIn: () => invoke<void>("ai2_start_sign_in"),
  /** Calls `onStatus` with the current Ai2 account status, then with every change. */
  subscribeAi2Status: (onStatus: (status: Ai2Status) => void) => {
    const on_status = new Channel<Ai2Status>();
    on_status.onmessage = onStatus;
    return invoke<void>("subscribe_ai2_status", { on_status });
  },
  ai2SignOut: () => invoke<void>("ai2_sign_out"),

  /** Calls `onStatus` with the current update status, then with every change. */
  subscribeUpdateStatus: (onStatus: (status: UpdateStatus) => void) => {
    const on_status = new Channel<UpdateStatus>();
    on_status.onmessage = onStatus;
    return invoke<void>("subscribe_update_status", { on_status });
  },
  /** Installs the downloaded update and restarts the app. */
  restartToUpdate: () => invoke<void>("restart_to_update"),
};

export function errorMessage(error: unknown): string {
  if (error && typeof error === "object" && "message" in error) {
    return String((error as AppError).message);
  }
  return String(error);
}

export function errorCode(error: unknown): string | null {
  if (error && typeof error === "object" && "code" in error) {
    return String((error as AppError).code);
  }
  return null;
}
