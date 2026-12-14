/** Settings' panes and the pieces several pages show (the palette, saved sets, the app menu): state one part of a page writes and another reads, kept in
 * the shell store (`useShell.settings`) so each reader subscribes for itself.
 * Not saved. */
export type SettingsMoments = {};
