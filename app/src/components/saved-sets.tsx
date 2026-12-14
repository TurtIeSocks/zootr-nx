import { Check, Loader2 } from "lucide-react";
import { type ReactNode, use, useState } from "react";
import { ArmedButton } from "@/components/armed-button";
import { Card } from "@/components/card";
import { BasicDialog, CancelFooter } from "@/components/dialogs";
import { Field } from "@/components/field";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { count } from "@/lib/format";
import { useRequest } from "@/lib/request";
import { type SetKinds, sameDraft, savedSets } from "@/lib/saved-sets";
import { useScope } from "@/lib/scope";
import { useSaveDraft } from "@/lib/use-save-config";
import { draftNow, useDraft } from "@/stores/draft";
import { NameContext, SetNameContext, useOpenSet } from "./saved-sets-name";

/** What a {@link SavedSets} card calls its sets and what they hold. */
export interface SetWords {
  /** The field's label: `Saved Plandos`. */
  label: string;
  hint: string;
  /** One set, lower case: `plando`. */
  noun: string;
  /** One thing a draft holds: `pin`. */
  unit: string;
  /** The note under an empty draft. */
  empty: string;
  /** The note under a draft no saved set keeps. */
  unsaved: string;
}

/** Props for {@link SavedSets}. */
interface SavedSetsProps {
  /** Which config draft the sets are kept from. */
  kind: keyof SetKinds;
  /** The select's id. */
  id: string;
  words: SetWords;
}

const capital = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

/** A draft's saved sets: pick one to load it, or keep the draft under a
 * name. */
export function SavedSets({ kind, id, words }: SavedSetsProps) {
  /** The saved set waiting on the replace dialog. */
  // biome-ignore lint/plugin/subscriptionLands: the select asks and the dialog answers, so both write it
  const [asking, setAsking] = useState<string | null>(null);

  return (
    <NameScope kind={kind}>
      <Card>
        <div className="p-4">
          <Field id={id} label={words.label} hint={words.hint}>
            <SetSelect
              kind={kind}
              id={id}
              words={words}
              setAsking={setAsking}
            />
            <div className="flex gap-2">
              <NameInput words={words} />
              <SaveButton kind={kind} />
              <DeleteButton kind={kind} />
            </div>
            <SetNote kind={kind} words={words} />
          </Field>
        </div>
        <ReplaceDialog
          kind={kind}
          words={words}
          asking={asking}
          setAsking={setAsking}
        />
      </Card>
    </NameScope>
  );
}

/** Holds the name Save keeps the draft as, and Delete drops, apart from
 * the select, so typing it draws only what shows it. Subscribes to
 * nothing. */
function NameScope({
  kind,
  children,
}: {
  kind: keyof SetKinds;
  children: ReactNode;
}) {
  const scope = useScope();

  const [name, setName] = useState(
    () => savedSets(kind).savedAs(draftNow(scope)) ?? "",
  );

  return (
    <NameContext value={name}>
      <SetNameContext value={setName}>{children}</SetNameContext>
    </NameContext>
  );
}

/** The select of saved sets: picking one loads it, or asks first when the
 * draft holds what no set keeps. Subscribes to the sets, the one the draft
 * matches and the request. */
function SetSelect({
  kind,
  id,
  words,
  setAsking,
}: Pick<SavedSetsProps, "kind" | "id" | "words"> & {
  setAsking: (name: string | null) => void;
}) {
  const { busy } = useRequest();
  const scope = useScope();
  const open = useOpenSet(kind, setAsking);

  const sets = savedSets(kind);

  const saved = useDraft((s) => sets.setsOf(s.config));
  const shown = useDraft((s) => sets.savedAs(s.config));

  const names = Object.keys(saved).sort();

  return (
    <Select
      value={shown ?? ""}
      disabled={busy || names.length === 0}
      onValueChange={(n) =>
        sets.unsaved(draftNow(scope)) ? setAsking(n) : open(n)
      }
    >
      <SelectTrigger id={id} className="w-full">
        <SetValue kind={kind} words={words} />
      </SelectTrigger>
      <SelectContent align="start">
        {names.map((n) => (
          <SelectItem key={n} value={n}>
            {n}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/** What the select shows with no set picked. Subscribes to the sets and
 * the draft's size. */
function SetValue({ kind, words }: Pick<SavedSetsProps, "kind" | "words">) {
  const sets = savedSets(kind);

  const saved = useDraft((s) => sets.setsOf(s.config));
  const size = useDraft((s) => sets.size(sets.draftOf(s.config)));

  return (
    <SelectValue
      placeholder={
        Object.keys(saved).length === 0
          ? "None saved yet"
          : size === 0
            ? `Load a saved ${words.noun}`
            : `Unsaved ${words.unit}s`
      }
    />
  );
}

/** The field the name is typed in. */
function NameInput({ words }: Pick<SavedSetsProps, "words">) {
  const name = use(NameContext);
  const setName = use(SetNameContext);

  return (
    <Input
      clearable={false}
      aria-label={`${capital(words.noun)} name`}
      placeholder={`${capital(words.noun)} name`}
      value={name}
      onChange={(e) => setName(e.target.value)}
    />
  );
}

/** Keeps the draft under the typed name. Subscribes to whether the draft
 * is empty or already kept under that name, and to the request. */
function SaveButton({ kind }: Pick<SavedSetsProps, "kind">) {
  const typed = use(NameContext).trim();
  const { busy } = useRequest();
  const store = useSaveDraft();

  const sets = savedSets(kind);

  const empty = useDraft((s) => sets.size(sets.draftOf(s.config)) === 0);
  const kept = useDraft((s) => {
    const was = sets.setsOf(s.config)[typed];
    return !!was && sameDraft(was, sets.draftOf(s.config));
  });

  return (
    <Button
      disabled={busy || !typed || empty || kept}
      onClick={() => store(sets.saveAs(typed))}
    >
      {busy && <Loader2 className="animate-spin" />}
      Save
    </Button>
  );
}

/** Drops the saved set by the typed name, once armed. Subscribes to
 * whether one is kept by that name, and to the request. */
function DeleteButton({ kind }: Pick<SavedSetsProps, "kind">) {
  const setName = use(SetNameContext);
  const typed = use(NameContext).trim();
  const { busy } = useRequest();
  const store = useSaveDraft();

  const sets = savedSets(kind);

  const kept = useDraft((s) => !!sets.setsOf(s.config)[typed]);

  return (
    <ArmedButton
      variant="secondary"
      verb="delete"
      disabled={busy || !kept}
      onAct={() => {
        setName("");
        void store(sets.remove(typed));
      }}
    >
      Delete
    </ArmedButton>
  );
}

/** The note under the field: what the draft holds and whether a set
 * keeps it. Subscribes to the draft's size and the set it matches. */
function SetNote({ kind, words }: Pick<SavedSetsProps, "kind" | "words">) {
  const sets = savedSets(kind);

  const size = useDraft((s) => sets.size(sets.draftOf(s.config)));
  const shown = useDraft((s) => sets.savedAs(s.config));

  return (
    <p className="flex items-center gap-1 text-ink-muted text-xs">
      {size === 0 ? (
        words.empty
      ) : shown ? (
        <>
          <Check className="size-3.5" />
          Saved as {shown}
        </>
      ) : (
        words.unsaved
      )}
    </p>
  );
}

/** Asks whether to replace the unsaved draft with the set picked.
 * Subscribes to the draft's size. */
function ReplaceDialog({
  kind,
  words,
  asking,
  setAsking,
}: Pick<SavedSetsProps, "kind" | "words"> & {
  asking: string | null;
  setAsking: (name: string | null) => void;
}) {
  const open = useOpenSet(kind, setAsking);

  const sets = savedSets(kind);

  const size = useDraft((s) => sets.size(sets.draftOf(s.config)));

  return (
    <BasicDialog
      open={asking !== null}
      onClose={() => setAsking(null)}
      title={`Replace the Unsaved ${capital(words.unit)}s?`}
      description={`Loading ${asking} replaces the ${count(size, words.unit)} below. Save them first to keep them.`}
    >
      <CancelFooter>
        <Button variant="destructive" onClick={() => asking && open(asking)}>
          Replace
        </Button>
      </CancelFooter>
    </BasicDialog>
  );
}
