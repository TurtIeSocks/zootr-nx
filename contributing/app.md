# The app

Tauri 2 with React and TypeScript, in `app/`. Its Rust side is `app/src-tauri`,
which is glue over the crates.

## Running it

```sh
cd app && pnpm install && pnpm tauri dev
```

- It's up once the output prints `zootr-app: replacing existing signature`.
- To look at it with no window in your way, on macOS, build the CLI and use
  `zootr app` from the same checkout: `start NAME`, then `see`, `click`, `shot`
  and `stop`. It runs this checkout's app out of sight on a copy of your data.
- `make app` runs everything CI does: types, lint, tests.

## Layers

`app/src` is layered, and imports only point down:

1. `app.tsx`, `main.tsx` and `shell/`
2. `routes/`, one folder per page. A pop-out window counts as one
3. `features/`, what more than one route shows
4. `components/`
5. `lib/`, `stores/` and the bindings

- A route never imports another route. What two routes show moves to
  `features/`, a plain piece to `components/`.
- A `.tsx` exports one component, named for its file, in 250 lines at most.
- A folder's files are private to it: other folders import its `index.ts`. A
  route's index offers one component, named for the folder. A feature's may
  offer several. Pieces a folder's subfolders share live in its `shared/`.
- `app/src/tree.ts` lists the routes and the features. A new folder goes there
  first, and `tree.test.ts` holds it to what's on disk.

## State

The stores are Zustand. The aim is that a change redraws only what shows it.

- A component subscribes to what its own root element or its own branching
  needs. A value only an inner element reads belongs to a component of that
  element. Never pass a store value down through props.
- Select the raw value with a plain selector: `useDev((s) => s.live.follow)`.
  Never the object around it, never a new object or array, and never
  `useShallow`: select each value on its own.
- A value read only in a handler or an effect comes from `getState()`.
- `usePath` is for a path handed in, or for a component that uses both the value
  and its setter. A setter alone is `setPath` in the handler.
- A hook that reads a store gives back one value. Two derived values are two
  hooks, each called by its own component.
- A `useState` only one element uses belongs to a component of that element.
  State one child writes and another reads lives in their parent. In a component
  drawn in one place, it goes in `useShell` (`stores/moments-*.ts`), reset where
  the local state was.
- `useMemo` only where a draw can come that its inputs didn't cause, or where
  something compares the result's identity. Otherwise derive in the body. The
  lint sees this for components only: for a hook, list what else draws its
  callers before adding or removing one.
- A new store hook goes in three lists, or `lint-stores.test.ts` fails:
  `app/lint/bare.grit`, `app/lint/stand-apart.grit`, `app/lint/lib/stores.js`.

## Order in a component

Store subscriptions, any other hook, `useState`, `useReducer`, local variables,
`useCallback`, `useMemo`, `useEffect`, then each return on its own, with a blank
line between groups. `node_modules/.bin/biome check --write .` adds the lines.
`groupsInOrder` reports a statement that can move up, and doesn't move it.

Biome (`biome.json`, `app/lint/`) holds most of this page. When it objects, its
message names the rule: fix the code rather than silence it.

## Bindings

`app/src/bindings.ts` is generated from the Tauri commands. When it's stale a
test fails and rewrites it. Commit the new file.
