import { z } from "zod";
import { ScreenElementIdSchema } from "./screen-element-id.ts";
import { SCREEN_LIMITS } from "./screen-limits.ts";
import { ScreenToneSchema } from "./screen-tone.ts";

/** Pictures, and the elements that show many small things: cards, facts, a picture alone, and texts to pick. */
const Label = z.string().max(SCREEN_LIMITS.label);
const Text = z.string().max(SCREEN_LIMITS.text);
const Key = z.string().max(SCREEN_LIMITS.key);
const Off = z.literal(true).optional();

/** The room pictures get: it is kept while one loads, and a sign stands in it when there is none. */
export const ScreenPictureShapeSchema = z.enum(["portrait", "square", "landscape"]);
/** A picture: a file of the plugin's folder `assets/`, or one a task of the plugin stored for the user as a `data:` URL of pixels, never SVG. */
export const ScreenPictureSchema = z.discriminatedUnion("from", [
  z.object({
    from: z.literal("asset"),
    path: z.string().min(1).max(300),
    /** The file for the dark theme, such as a logo in light letters; without it `path` is for both. */
    dark: z.string().min(1).max(300).optional(),
  }),
  z.object({ from: z.literal("kv"), key: z.string().min(1).max(256) }),
]);

export type ScreenPictureShape = z.infer<typeof ScreenPictureShapeSchema>;
export type ScreenPicture = z.infer<typeof ScreenPictureSchema>;

export const contentElements = [
  /** Things to choose one of, each with more to say than a label. */
  z.object({
    type: z.literal("cards"),
    id: ScreenElementIdSchema,
    label: Label,
    items: z
      .array(
        z.object({
          key: Key,
          title: Label,
          subtitle: Label.optional(),
          text: Text.optional(),
          picture: ScreenPictureSchema.optional(),
          selected: z.literal(true).optional(),
          /** Short ones, beside each other: "112 min". */
          facts: z.array(Label).max(SCREEN_LIMITS.items).optional(),
          /** A mark: "In the file". */
          badge: Label.optional(),
          badgeTone: ScreenToneSchema.optional(),
        }),
      )
      .max(SCREEN_LIMITS.items),
    pictures: ScreenPictureShapeSchema.optional(),
    disabled: Off,
  }),
  /** Names with values, to read. */
  z.object({
    type: z.literal("facts"),
    id: ScreenElementIdSchema,
    items: z
      .array(
        z.object({
          name: Label,
          value: Text,
          info: Label.optional(),
          was: Text.optional(),
          /** Of the value. */
          tone: ScreenToneSchema.optional(),
        }),
      )
      .max(SCREEN_LIMITS.items),
  }),
  z.object({
    type: z.literal("image"),
    id: ScreenElementIdSchema,
    picture: ScreenPictureSchema,
    /** What it shows, for who does not see it; empty when a text beside it says it. */
    alt: Label,
    /** `line`: as high as a line of text, for a logo beside words. */
    size: z.enum(["line", "small", "large"]).optional(),
    shape: ScreenPictureShapeSchema.optional(),
  }),
  /** Texts the user can write into a field that takes them, at its cursor. A `label` stands on the button instead of the text. */
  z.object({
    type: z.literal("snippets"),
    id: ScreenElementIdSchema,
    label: Label,
    items: z
      .array(z.object({ text: Label, label: Label.optional(), info: Label.optional() }))
      .max(SCREEN_LIMITS.items),
    disabled: Off,
  }),
] as const;
