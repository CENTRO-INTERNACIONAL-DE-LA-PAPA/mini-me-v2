import type { ComponentType } from "react";
import type { MessageStatus } from "../../protocol/types";

/** What a renderer gets. Any field of `preview` may be missing; only kinds that take an answer
 * use the IDs and `replyStatus`. */
export interface RendererProps {
  preview: unknown;
  /** The Asset holding the component's data. */
  sourceAssetId?: string | null;
  /** The user's answer; null until answered. */
  answer?: unknown;
  projectId?: string;
  messageId?: string;
  componentId?: string;
  replyStatus?: MessageStatus;
  /** The solid colour of the Mini-Me that wrote the reply, for kinds that draw in it. */
  color?: string;
}

/** Draws one version of a kind. */
export type Renderer = ComponentType<RendererProps>;

/** A kind's renderer per data version; old versions stay so stored replies still render. */
export type Renderers = Record<number, Renderer>;
