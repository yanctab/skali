import {
  Button,
  ConfirmDialog,
  FormField,
  Hint,
  Message,
  TextArea,
  TextInput,
  type TilePageProps,
} from "@skali/kit";
import { useEffect, useState, type FormEvent, type ReactNode } from "react";
import { SuggestionVerdict } from "./AskForNewTime";
import { closeOnEscape } from "./EventForm";
import {
  acceptedStart,
  answerRequest,
  blank,
  checkTime,
  closeRequests,
  isOpen,
  rowProblem,
  type Answer,
  type Row,
  type SentRequest,
  type Verdict,
} from "./requests";
import { day, dayName, gameTitle, today } from "./schedule";
import { calendarTexts } from "./texts";

interface HandlerActionsProps {
  client: TilePageProps["client"];
  moduleId: string;
  request: SentRequest;
  onChanged: () => void;
}

/**
 * What the handler may answer a request: in progress, accept or decline while
 * it is open, and accept again or decline once it is accepted.
 */
export function HandlerActions(props: HandlerActionsProps) {
  const { request, onChanged } = props;
  const [form, setForm] = useState<"progress" | "accept" | "decline" | null>(null);
  if (request.state === "declined") return <CloseRequest {...props} />;
  const done = () => {
    setForm(null);
    onChanged();
  };
  const shared = { ...props, onDone: done, onCancel: () => setForm(null) };
  if (form === "progress") return <ProgressForm {...shared} />;
  if (form === "accept") return <AcceptForm {...shared} />;
  if (form === "decline") return <DeclineForm {...shared} />;
  return (
    <div className="flex flex-wrap gap-2">
      <Button onClick={() => setForm("accept")}>
        {isOpen(request) ? calendarTexts.accept : calendarTexts.acceptAgain}
      </Button>
      {isOpen(request) && (
        <Button variant="secondary" onClick={() => setForm("progress")}>
          {calendarTexts.setInProgress}
        </Button>
      )}
      <Button variant="quiet" onClick={() => setForm("decline")}>
        {calendarTexts.decline}
      </Button>
      <CloseRequest {...props} />
    </div>
  );
}

/** Ends the request sooner than the day after its game, after a question. */
function CloseRequest({ client, moduleId, request, onChanged }: HandlerActionsProps) {
  const [asked, setAsked] = useState(false);
  const [failed, setFailed] = useState(false);
  const { game } = request;

  async function confirm() {
    setAsked(false);
    setFailed(false);
    try {
      await closeRequests(client, moduleId, [request.id]);
    } catch {
      setFailed(true);
    }
    onChanged();
  }

  return (
    <div className="flex flex-col items-start gap-2">
      {failed && <Message>{calendarTexts.closeFailed}</Message>}
      <Button variant="quiet" onClick={() => setAsked(true)}>
        {calendarTexts.closeRequest}
      </Button>
      {asked && (
        <ConfirmDialog
          destructive
          confirmLabel={calendarTexts.closeRequest}
          onConfirm={() => void confirm()}
          onCancel={() => setAsked(false)}
        >
          {calendarTexts.askClose(gameTitle(game), dayName(day(game.starts_at)))}
        </ConfirmDialog>
      )}
    </div>
  );
}

type FormProps = Omit<HandlerActionsProps, "onChanged"> & {
  onDone: () => void;
  onCancel: () => void;
};

interface AnswerFormProps {
  submit: string;
  /** What to send; null while the fields don't allow it. */
  answer: (comment: string) => Answer | null;
  /** The comment the form starts with. */
  comment?: string;
  form: FormProps;
  children?: ReactNode;
}

/** The fields of one answer, its comment, and the sending of it. */
function AnswerForm({ submit, answer, comment: before = "", form, children }: AnswerFormProps) {
  const { client, moduleId, request, onDone, onCancel } = form;
  const [comment, setComment] = useState(before);
  const [waiting, setWaiting] = useState(false);
  const [failed, setFailed] = useState(false);

  async function send(event: FormEvent) {
    event.preventDefault();
    const written = answer(comment);
    if (!written) return;
    setFailed(false);
    setWaiting(true);
    try {
      await answerRequest(client, moduleId, request.id, written);
      onDone();
    } catch {
      setFailed(true);
      setWaiting(false);
    }
  }

  return (
    <form
      noValidate
      onSubmit={send}
      onKeyDown={(event) => closeOnEscape(event, onCancel)}
      className="flex flex-col gap-3"
    >
      {children}
      <FormField label={calendarTexts.requestComment}>
        <TextArea maxLength={1000} value={comment} onChange={(e) => setComment(e.target.value)} />
      </FormField>
      {failed && <Message>{calendarTexts.answerFailed}</Message>}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" aria-disabled={waiting}>
          {submit}
        </Button>
        <Button variant="quiet" onClick={onCancel}>
          {calendarTexts.cancelForm}
        </Button>
      </div>
    </form>
  );
}

function ProgressForm(props: FormProps) {
  return (
    <AnswerForm
      form={props}
      submit={calendarTexts.setInProgress}
      comment={props.request.details?.answer}
      answer={(comment) => ({ state: "in_progress", comment })}
    />
  );
}

/** The exact time that is agreed to, checked as a warning only. */
export function AcceptForm(props: FormProps) {
  const { client, moduleId, request } = props;
  const [start, setStart] = useState(() => acceptedStart(request));
  const [verdict, setVerdict] = useState<Verdict>();
  const [tried, setTried] = useState(false);
  const { date, time } = start;
  const past = date !== "" && date < today();
  const startsAt = date && time && !past ? `${date}T${time}` : null;

  useEffect(() => {
    setVerdict(undefined);
    if (!startsAt) return;
    let current = true;
    // Not at each key: a date is typed in parts
    const wait = setTimeout(() => {
      checkTime(client, moduleId, request.id, startsAt).then(
        (read) => {
          if (current) setVerdict(read);
        },
        // Without it the time is accepted unchecked
        () => {},
      );
    }, 300);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [client, moduleId, request.id, startsAt]);

  return (
    <AnswerForm
      form={props}
      submit={calendarTexts.accept}
      answer={(comment) => {
        setTried(true);
        return startsAt ? { state: "accepted", starts_at: startsAt, comment } : null;
      }}
    >
      <Hint>{calendarTexts.acceptHint}</Hint>
      <div className="grid grid-cols-2 gap-3">
        <FormField
          label={calendarTexts.suggestedDate}
          error={
            past ? calendarTexts.datePast : tried && !date ? calendarTexts.dateMissing : undefined
          }
        >
          <TextInput
            autoFocus
            type="date"
            value={date}
            onChange={(e) => setStart({ date: e.target.value, time })}
          />
        </FormField>
        <FormField
          label={calendarTexts.agreedStart}
          error={tried && !time ? calendarTexts.startMissing : undefined}
        >
          <TextInput
            type="time"
            value={time}
            onChange={(e) => setStart({ date, time: e.target.value })}
          />
        </FormField>
      </div>
      <div role="status">{verdict && <SuggestionVerdict verdict={verdict} />}</div>
    </AnswerForm>
  );
}

/** Declines, with a new suggestion where one is filled in. */
function DeclineForm(props: FormProps) {
  const [row, setRow] = useState<Row>({ date: "", from: "", to: "" });
  const problem = blank(row) ? null : rowProblem(row, today());
  const change = (part: Partial<Row>) => setRow({ ...row, ...part });
  const { date, from, to } = row;
  return (
    <AnswerForm
      form={props}
      submit={calendarTexts.decline}
      answer={(comment) => {
        if (problem) return null;
        const suggestion = { date, ...(from && { from }), ...(to && { to }) };
        return { state: "declined", comment, ...(!blank(row) && { suggestion }) };
      }}
    >
      <Hint>{calendarTexts.declineHint}</Hint>
      <FormField
        label={calendarTexts.suggestedDate}
        error={
          problem === "date"
            ? calendarTexts.dateMissing
            : problem === "past"
              ? calendarTexts.datePast
              : undefined
        }
      >
        <TextInput
          autoFocus
          type="date"
          value={date}
          onChange={(e) => change({ date: e.target.value })}
        />
      </FormField>
      <div className="grid grid-cols-2 gap-3">
        <FormField
          label={calendarTexts.windowFrom}
          error={problem === "from" ? calendarTexts.fromMissing : undefined}
        >
          <TextInput type="time" value={from} onChange={(e) => change({ from: e.target.value })} />
        </FormField>
        <FormField
          label={calendarTexts.windowTo}
          error={problem === "to" ? calendarTexts.toEarly : undefined}
        >
          <TextInput type="time" value={to} onChange={(e) => change({ to: e.target.value })} />
        </FormField>
      </div>
    </AnswerForm>
  );
}
