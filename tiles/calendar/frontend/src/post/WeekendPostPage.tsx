import {
  Button,
  KeyLines,
  Message,
  PageLayout,
  Panel,
  SectionTitle,
  type TilePageProps,
} from "@skali/kit";
import { type ComponentProps, useEffect, useMemo, useState } from "react";
import { dayName } from "../schedule";
import { calendarTexts } from "../texts";
import { HeldNote } from "./HeldNote";
import { SentLately, useLately } from "./MailSendings";
import { MailStep } from "./MailStep";
import { Picture } from "./Picture";
import { PostRows, type Post, type ShortNames, type Side } from "./PostRows";
import { PostText, askedFor, writeText } from "./PostText";
import { Sample } from "./Sample";

interface Weekend {
  saturday: string;
  sunday: string;
  may_send: boolean;
}

type SenderStepsProps = ComponentProps<typeof MailStep> & {
  record: ReturnType<typeof useLately>;
};

/** The third step and Sent lately, for one who may mail the post. */
export function SenderSteps({ record, ...mail }: SenderStepsProps) {
  return (
    <>
      <Panel>
        <SectionTitle as="h2">{calendarTexts.mailStep}</SectionTitle>
        <MailStep {...mail} />
      </Panel>
      <Panel>
        <SectionTitle as="h2">{calendarTexts.sentLately}</SectionTitle>
        <SentLately {...record} />
      </Panel>
    </>
  );
}

/** The weekend the post is about, and on Generate its home games and the text and picture. */
export function WeekendPostPage({ client, moduleId }: TilePageProps) {
  const [weekend, setWeekend] = useState<Weekend | null>(null);
  const [failed, setFailed] = useState(false);
  const [post, setPost] = useState<Post | null>(null);
  const [unticked, setUnticked] = useState<ReadonlySet<string>>(new Set());
  const [reading, setReading] = useState(false);
  const [unread, setUnread] = useState(false);
  const [text, setText] = useState<string | null>(null);
  const [picture, setPicture] = useState<ComponentProps<typeof Picture> | null>(null);
  const [unwritten, setUnwritten] = useState(false);
  const [changed, setChanged] = useState(false);
  const [names, setNames] = useState<ShortNames>({});
  const [refused, setRefused] = useState<{ row: string; side: Side } | null>(null);

  useEffect(() => {
    client
      .readModule<Weekend>(moduleId, "/weekend-post/weekend")
      .then(setWeekend, () => setFailed(true));
  }, [client, moduleId]);

  // Grows after each send: the checks and what was sent have changed
  const [version, setVersion] = useState(0);
  const maySend = weekend?.may_send ?? false;
  const record = useLately({ client, moduleId }, version, maySend);
  const current = useMemo(() => post && askedFor(post, unticked, names), [post, unticked, names]);
  // The games and names the text in the box was written for
  const [written, setWritten] = useState<typeof current>(null);
  // What the mail is made of; nothing while the text of the last change is under way
  const asked = useMemo(
    () => (current && written === current ? { ...current, ...(text !== null && { text }) } : null),
    [current, written, text],
  );

  // Written anew for each read of the games, each tick and each name
  useEffect(() => {
    if (!post) return;
    // A later tick or name overtakes the answer to an earlier one
    let overtaken = false;
    setUnwritten(false);
    writeText(client, moduleId, post, unticked, names).then(
      (answer) => {
        if (overtaken) return;
        if (answer !== "rows_changed") {
          setText(answer?.text ?? null);
          setWritten(current);
          setPicture(
            answer && {
              png: answer.png_base64,
              reason: answer.picture_refused,
              game: answer.picture_refused_game,
              side: answer.picture_refused_side,
            },
          );
          const { picture_refused_row: row, picture_refused_side: side } = answer ?? {};
          setRefused(row && side ? { row, side } : null);
          return;
        }
        setChanged(true);
        void read();
      },
      () => {
        if (overtaken) return;
        setText(null);
        setPicture(null);
        setRefused(null);
        setUnwritten(true);
      },
    );
    return () => {
      overtaken = true;
    };
  }, [client, moduleId, post, unticked, names, current]);

  async function read() {
    setUnread(false);
    setText(null);
    setPicture(null);
    setRefused(null);
    setReading(true);
    try {
      setPost(await client.readModule<Post>(moduleId, "/weekend-post"));
      // Read anew, every game is ticked and has its full names
      setUnticked(new Set());
      setNames({});
    } catch {
      setPost(null);
      setUnread(true);
    }
    setReading(false);
  }

  function generate() {
    setChanged(false);
    void read();
  }

  function tick(id: string, ticked: boolean) {
    const next = new Set(unticked);
    if (ticked) next.delete(id);
    else next.add(id);
    setUnticked(next);
  }

  function rename(id: string, side: Side, name: string | null) {
    if ((names[id]?.[side] ?? null) === name) return;
    const row = { ...names[id] };
    if (name === null) delete row[side];
    else row[side] = name;
    setNames({ ...names, [id]: row });
    // Of the picture before this name, until the next one is drawn
    setRefused(null);
  }

  return (
    <PageLayout title={calendarTexts.weekendPost} lead={calendarTexts.weekendPostLead}>
      <div className="flex max-w-2xl flex-col gap-6">
        <Panel>
          <SectionTitle as="h2">{calendarTexts.weekendStep}</SectionTitle>
          <div className="flex flex-col gap-4">
            {record.lately?.held && <HeldNote held={record.lately.held} />}
            {failed && <Message>{calendarTexts.weekendUnread}</Message>}
            {weekend && (
              <>
                <KeyLines>
                  <li>{dayName(weekend.saturday)}</li>
                  <li>{dayName(weekend.sunday)}</li>
                </KeyLines>
                <div>
                  <Button
                    variant="accent"
                    aria-disabled={reading}
                    onClick={() => !reading && generate()}
                  >
                    {calendarTexts.generate}
                  </Button>
                </div>
              </>
            )}
            {unread && <Message>{calendarTexts.gamesUnread}</Message>}
            {changed && <p role="status">{calendarTexts.gamesChanged}</p>}
            {post && (
              <PostRows
                post={post}
                unticked={unticked}
                onTick={tick}
                names={names}
                refused={refused}
                onName={rename}
              />
            )}
          </div>
        </Panel>
        <Panel>
          <SectionTitle as="h2">{calendarTexts.pictureStep}</SectionTitle>
          <div className="flex flex-col gap-4">
            {!post && (
              <>
                <p>{calendarTexts.beforeGames}</p>
                <Sample moduleId={moduleId} />
              </>
            )}
            {unwritten && <Message>{calendarTexts.textUnwritten}</Message>}
            {picture && <Picture {...picture} />}
            {text !== null && <PostText text={text} onText={setText} />}
          </div>
        </Panel>
        {maySend && (
          <SenderSteps
            record={record}
            client={client}
            moduleId={moduleId}
            asked={asked}
            version={version}
            onSent={() => setVersion((count) => count + 1)}
            onRowsChanged={() => {
              setChanged(true);
              void read();
            }}
          />
        )}
      </div>
    </PageLayout>
  );
}
