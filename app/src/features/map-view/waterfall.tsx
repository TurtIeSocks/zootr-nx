import type { ReactNode } from "react";
import {
  commands,
  type DevCard,
  type RoomCopy,
  type RuleLine,
} from "@/bindings";
import { InlineError } from "@/components/callout";
import { OpenAt } from "@/features/map-view/open-at";
import { OverrideButton } from "@/features/map-view/override-button";
import { usePanel } from "@/features/map-view/panel-store";
import { RuleLineView } from "@/features/map-view/rule-line-view";
import { RULE_LOOKS } from "@/features/map-view/rule-looks";
import { seedName, unkey } from "@/features/map-view/seed-name";
import { SummedUp } from "@/features/map-view/summed-up";
import { call } from "@/lib/api";
import { RequestProvider } from "@/lib/request-provider";
import { useLoad } from "@/lib/use-load";
import { useChecks } from "@/stores/checks";

/** Reads a check's card, by `hash@version@seed`: new logic, or another
 * run's seed, reads it again. */
const loadCard = async (key: string): Promise<DevCard> => {
  const [hash, seed] = unkey(key);
  return call(commands.devCheckCard(hash, seed));
};

/** A check's logic in dev mode, top down as the data reads: the ways into
 * its place, into its room or map, its own rule, what the code adds, then
 * the item sets that get it. Each line says where it's written and opens
 * there. */
export function Waterfall({ hash }: { hash: string }) {
  const seed = useChecks((s) => s.id);

  const version = usePanel((s) => s.dev.logic?.version ?? 0);

  const loaded = useLoad(loadCard, `${hash}@${version}@${seed}`, true);

  if (loaded.status === "loading")
    return <p className="mt-2 text-ink-faint text-xs">Reading its logic…</p>;

  if (loaded.status === "error")
    return <InlineError error={loaded.error} className="mt-2" />;

  const card = loaded.data;
  const { fall, disk } = card;

  return (
    <RequestProvider>
      <div className="mt-1 text-[13px]" data-waterfall>
        <p className="mt-1 text-xs">
          <span className="text-ink-faint">Rule: </span>
          <span className={RULE_LOOKS[fall.rule].className}>●</span>{" "}
          {RULE_LOOKS[fall.rule].label}
          {!disk && (
            <span className="text-ink-faint"> · the built-in copy</span>
          )}
        </p>
        <Step n={1} name="Area">
          {fall.place ? (
            <p className="text-ink-muted text-xs">
              {fall.place.name}
              {!fall.place.derived && " · derived = false"}{" "}
              <OpenAt at={fall.place.at} disk={disk} />
            </p>
          ) : (
            <p className="text-ink-faint text-xs">No place holds it.</p>
          )}
          <ul>
            {fall.area.map((w) => (
              <RuleLineView
                key={`${w.at.path}:${w.at.line}`}
                line={w}
                disk={disk}
              />
            ))}
          </ul>
        </Step>
        <Step n={2} name="Room or map">
          <Ways card={card} />
        </Step>
        <Step n={3} name="Check">
          <Checks card={card} hash={hash} />
        </Step>
        <Step n={4} name="Added by code">
          <Added card={card} />
        </Step>
        <Step n={5} name="Summed up">
          <SummedUp hash={hash} version={version} />
        </Step>
      </div>
    </RequestProvider>
  );
}

/** Props for {@link Step}. */
interface StepProps {
  n: number;
  name: string;
  children: ReactNode;
}

/** One step of the waterfall, numbered. */
function Step({ n, name, children }: StepProps) {
  return (
    <section className="mt-2 border-line border-t pt-1.5">
      <h3 className="font-medium text-xs">
        {n}. {name}
      </h3>
      {children}
    </section>
  );
}

/** Whether an entry of yours can go over `line`: a moved place's own are
 * edited where they're drawn (hand-owned places spec). */
const overridable = (line: RuleLine) =>
  !line.yours && !line.at.path.endsWith(".drawn.toml");

/** Step 2 for each room or map holding the check: your links files on the
 * way down, then the room links into its part. */
function Ways({ card }: { card: DevCard }) {
  const { disk } = card;

  return card.fall.copies.map((copy: RoomCopy) => (
    <div key={`${copy.leaf} ${copy.check.at.line}`} className="mt-1">
      <p className="text-ink-muted text-xs">
        {copy.name || copy.leaf}
        {!copy.live && " · its derived files don't drive logic"}
      </p>
      <ul>
        {copy.ways.map((w) => (
          <RuleLineView
            key={`${w.at.path}:${w.at.line}`}
            line={w}
            disk={disk}
          />
        ))}
        {copy.links.map((l) => (
          <RuleLineView
            key={`${l.line.at.path}:${l.line.at.line}:${l.to_part}`}
            line={l.line}
            disk={disk}
          >
            {disk && overridable(l.line) && (
              <OverrideButton
                what={l.line.what}
                write={() =>
                  call(
                    commands.devOverrideLink(
                      l.leaf,
                      l.from,
                      l.to,
                      l.to_part,
                      l.via,
                    ),
                  )
                }
              />
            )}
          </RuleLineView>
        ))}
      </ul>
      {copy.ways.length + copy.links.length === 0 && (
        <p className="text-ink-faint text-xs">Nothing on the way in.</p>
      )}
    </div>
  ));
}

/** Step 3: the check's winning entry in each room holding it, the derived
 * one yours replaced struck through under it, or its hand rule. */
function Checks({ card, hash }: { card: DevCard; hash: string }) {
  const { disk, fall } = card;

  return (
    <ul>
      {fall.copies.map((copy) => (
        <RuleLineView
          key={`${copy.leaf} ${copy.check.at.line}`}
          line={{
            ...copy.check,
            what: `${copy.name || copy.leaf}${copy.live ? "" : ", not driving logic"}`,
          }}
          disk={disk}
        >
          {copy.replaced && (
            <ul>
              <RuleLineView line={copy.replaced} disk={disk} struck />
            </ul>
          )}
          {disk && copy.live && overridable(copy.check) && (
            <OverrideButton
              what={`the check in ${copy.name || copy.leaf}`}
              write={() => call(commands.devOverrideCheck(hash, copy.leaf))}
            />
          )}
        </RuleLineView>
      ))}
      {fall.hand && <RuleLineView line={fall.hand} disk={disk} />}
      {fall.copies.length === 0 && !fall.hand && (
        <li className="mt-1 text-ink-muted text-xs">
          No rule: the solver asks the obstacles of its place in the game data.
        </li>
      )}
      {fall.mark && (
        <li className="mt-1 text-xs">
          <span className="text-ink-faint">
            {fall.mark.impossible ? "Impossible: " : "Gap: "}
          </span>
          <span className="text-ink">{fall.mark.why}</span>{" "}
          <OpenAt at={fall.mark.at} disk={disk} />
        </li>
      )}
    </ul>
  );
}

/** Step 4: what the solver's code adds that no file says, each with the
 * code it comes from. */
function Added({ card }: { card: DevCard }) {
  if (card.added_error)
    return <p className="text-ink-faint text-xs">{card.added_error}</p>;

  if (card.added.length === 0)
    return <p className="text-ink-faint text-xs">Nothing.</p>;

  return (
    <ul>
      {card.added.map((a) => (
        <li key={`${a.at.path}:${a.at.line}`} className="mt-1">
          <div className="flex flex-wrap items-baseline gap-x-1.5">
            <span className="text-ink-faint">{a.what}</span>
            <span className="font-medium font-mono text-[12px] text-ink">
              {a.word ?? a.needs}
            </span>
          </div>
          {a.word && (
            <p className="break-words font-mono text-[11px] text-ink-muted">
              {a.needs}
            </p>
          )}
          <p className="font-mono text-[11px] text-ink-muted">{a.code}</p>
          <OpenAt at={a.at} code disk={card.disk} />
        </li>
      ))}
      <li className="mt-1 text-[11px] text-ink-faint">
        {card.seed
          ? `As ${seedName(card.seed)} asks it.`
          : "As a seed with every shuffle on asks it."}
      </li>
    </ul>
  );
}
