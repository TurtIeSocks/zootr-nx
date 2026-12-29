import type { Place } from "@/stores/shell";

/** One help bubble's words, and a place in the app it can send you to. */
export interface Topic {
  title: string;
  /** One to three short sentences, one per entry. */
  body: string[];
  link?: { label: string; to: Place };
  /** The page it sits on, which the search shows it under. A field's
   * topic is named by the field instead. */
  at?: Place;
}

/** Every help text the app shows, by topic id. Plain words only: no
 * target named, nothing on getting the game, and nothing the element
 * beside it already says. */
export const TOPICS = {
  "game-dump": {
    title: "Game Dump",
    body: [
      "Your own copy of the game, with the 1.1.1 update.",
      "zootr reads it to build each seed and never changes it.",
    ],
  },
  "ap-slot": {
    title: "Slot",
    at: { tab: "Play" },
    body: [
      "Your slot's file (.apznx) comes from whoever hosts the multiworld.",
      "Pick it when you make the playthrough, then Generate, Play, and Connect. Until the playthrough starts, a new file dropped on the slot replaces it.",
    ],
  },
  "ap-room": {
    title: "Room",
    at: { tab: "Play" },
    body: [
      "The server address and password come from whoever hosts. Your slot name is in the slot file.",
    ],
  },
  spoiler: {
    title: "Spoiler Log",
    at: { tab: "Spoiler" },
    body: [
      "Spheres shows what you can reach in turn, each column opening the next. Way of the Hero (★) marks what the game can't be finished without.",
      "Pick a check: what it needs glows gold, dashed when one of several will do, and what it opens glows blue.",
    ],
  },
  drift: {
    title: "Changes",
    body: [
      "Settings save as you change them. The game changes only when you generate a new seed.",
      "In a playthrough, changes count from its seed, colors, music and pins included. The defaults for new playthroughs have no seed to count from.",
      "Once the playthrough has started, only colors and music can change, and Apply to This Run paints its seed again, with the same shuffle.",
    ],
  },
  plando: {
    title: "Plando",
    at: { section: "plando" },
    body: [
      "Pin an item to a check, and the shuffle leaves it there.",
      "A check is any place that can hold an item.",
      "The next seed you generate gets these pins and shuffles everything else around them. Each change saves as you make it.",
    ],
  },
  colors: {
    title: "Colors",
    at: { section: "colors" },
    body: [
      "Recolor Link, his gear, masks and bags, Epona, Navi, sword slashes, the sky and the HUD, put the world in a season, or hang Christmas lights. Colors don't change the shuffle, and a share code leaves them out.",
      "Random draws a color, or a season, when the seed is built. Shift-click Randomize to draw them now and tweak them. Christmas lights are yours to turn on: Randomize leaves them as they are.",
      "The next seed you generate is painted this way. To paint the installed seed again without a new shuffle, use Apply to Installed Seed on the bar at the foot of the page. Each change saves as you make it.",
    ],
  },
  audio: {
    title: "Audio",
    at: { section: "audio" },
    body: [
      "Shuffle the game's music within its kind: area, battle, cutscene, fanfare and ocarina songs, Link's voice by age, the NPCs' voices, and sound effects. Music doesn't change the shuffle, and a share code leaves it out.",
      "Shuffle trades songs so each plays somewhere once; Random lets one song play in many places. Fanfares, cutscene songs and ocarina songs trade only with ones of a similar length. Link's voice trades within his age: each cue (a sword swing, a fall) takes another's takes. An NPC voice is shared by every NPC that uses it, and they change together; cutscene lines keep their own voice, and a line the new voice has no take for goes quiet. NPC voices also have Chaos: each voice keeps all its lines, and each line plays some voice's clip of the same feeling, so a laugh is always someone's laugh. Sound effects trade across the whole game: a bomb can crow like a cucco, a pot can rattle like a locked door.",
      "The next seed you generate plays it this way. To play it in the installed seed without a new shuffle, use Apply to Installed Seed on the bar at the foot of the page. Each change saves as you make it.",
    ],
  },
  target: {
    title: "Targets",
    at: { section: "targets" },
    body: [
      "One is enough to play.",
      "Import adds a target someone shared with you, and the copy button on a card shares yours.",
    ],
  },
  "mod-folder": {
    title: "Mod Folder",
    body: ["If a seed doesn't show up in game, check this folder first."],
  },
  "control-socket": {
    title: "Control Socket",
    body: [
      "Lets Checks, Items and Live follow the running game, on a target that offers one.",
    ],
    link: { label: "Open Live", to: { tab: "Live" } },
  },
  variables: {
    title: "Variables",
    at: { section: "targets" },
    body: [
      "A word in braces, like {game}, becomes a path when zootr uses the field.",
      "Variables, at the foot of this page, lists them all.",
    ],
  },
  checks: {
    title: "Checks",
    at: { tab: "Checks" },
    body: [
      "They tick as you play, while the game is running.",
      "Hidden ones show once the game reports them, untracked ones never tick. Skip counts a check as done and turns its icon gold, here and on the map, but Have shows only what Link holds: ticked, or got by hand. A teal eye marks a check whose item Link saw but hasn't got: a pot he broke, or a pickup he came near. The second filter shows only those, or hides them. Each area counts its checks by how they stand.",
      "Nearest puts the areas nearest Link first while the game runs, each check saying how far: metres in his map, doors beyond it. It sorts again once he moves on, never while the pointer is on the list. Option-click an area's name to fold every area, or use Expand all and Collapse all beside the search. Press / to search.",
    ],
  },
  map: {
    title: "Map",
    at: { tab: "Map" },
    body: [
      "Each check on the pause map, coloured as on the Checks tab, with a teal ring round those Link knows, and an eye on an area that holds any. Its filters are the Checks tab's. Hover a check for its details, and click it to keep them open. The list beside the map holds the checks it shows, and those no map shows yet, with a search. On an area's map, an arrow at each way out names the area it leads to and opens it.",
      "A door shows ? until you've been through it. Follow marks where Link stands and takes the map with him. Picking a level, dragging or scrolling to zoom leaves the mark on but stops the map moving: click Follow to go back to him, or Following to turn it off. It starts on in the pop out. Fill the view, by the zoom buttons, opens each map zoomed to fill the window, as the minimap always does. Search for an area from the top, pick a floor down the left, and an age bottom left: it leaves out checks only the other age can get. Auto shows Link's age in the running game. Settings, top right, pick which checks get pins and how big they are, colour Link's marker and the background behind the maps, and can hide what the game's own map would: a dungeon until Link finds its map, an area until he's been there. The layers button below them lists every kind of check with its icon: turn one off and its checks stop getting pins, leave the list beside the map, and come off an area's count. Dream World checks there does the same for all of the Dream World's. Leave the map and come back to find it as you left it: with Link while following, else on the level you last had.",
    ],
  },
  items: {
    title: "Items",
    at: { tab: "Items" },
    body: [
      "Faded is missing, pips show an upgrade's level, a number counts.",
      "Pop out keeps the grid in its own window beside the game.",
    ],
  },
  "live-status": {
    title: "Live",
    at: { tab: "Live" },
    body: [
      "Live follows the game while it runs. Nothing ticks while it's closed.",
      "With autosaves only, changes show each time the game saves.",
    ],
  },
  "app-logs": {
    title: "Logs",
    at: { section: "logs" },
    body: [
      "What the app did and what went wrong, newest at the bottom.",
      "To report a bug, use Report a bug in the zootr-nx menu: Save Report packs these logs with your settings and save.",
    ],
  },
  "save-editor": {
    title: "Save Editor",
    at: { tab: "Save" },
    body: [
      "Close the game that plays the save first: it writes over its saves as it plays.",
      "On Items, click raises, right-click or Backspace lowers. Presets wait for Save.",
    ],
  },
} satisfies Record<string, Topic>;

/** A topic's id. */
export type TopicId = keyof typeof TOPICS;

/** What a bubble explains: a catalog id, or a topic made where it's used. */
export type HelpTopic = TopicId | Topic;

/** Each settings group's page bubble, by group name. */
export const GROUP_HELP: Record<string, Topic> = {
  Enhancements: {
    title: "Enhancements",
    body: [
      "Comfort, time savers and changes to how Link plays. Nothing here shuffles items or opens areas.",
      "Skip Cutscenes leaves in the ones that give an item, move Link or tell a hint that's on.",
    ],
  },
  Logic: {
    title: "Logic",
    body: [
      "How items are placed, how old Link starts, what he needs before Ganondorf and which items either Link can use.",
    ],
  },
  Access: {
    title: "Access",
    body: [
      "What stands open from the start, and where doors, warps and spawns lead.",
    ],
  },
  Inventory: {
    title: "Inventory",
    body: [
      "What a new game starts with. Each item leaves the shuffle, and its spot holds the Starting Item Filler instead.",
      "Click an item to raise it, right-click or Backspace to lower it.",
    ],
  },
  Shuffles: {
    title: "Shuffles",
    body: [
      "Which places, people and things become checks, and what dungeons give and where their keys go.",
    ],
  },
  "Item Pool": {
    title: "Item Pool",
    body: [
      "What the pool holds: the moves, bags and souls Link has to find, ice traps, and how much ammo a check gives.",
    ],
  },
  Shops: {
    title: "Shops",
    body: [
      "Which shops, scrubs and merchants sell a check, and what they and the Great Fairies ask.",
    ],
  },
  Hints: {
    title: "Hints",
    body: [
      "Who tells Link where items are and what rewards hold: gossip stones, people and signs.",
    ],
  },
  Enemies: {
    title: "Enemies",
    body: ["Which enemies stand where, and how hard they fight."],
  },
  Pro: {
    title: "Pro",
    body: [
      "Tricks a seasoned player does that logic leaves out. Each one on lets logic expect Link to manage without what it names.",
      "All off by default, so logic asks for everything a first run needs.",
    ],
  },
};
