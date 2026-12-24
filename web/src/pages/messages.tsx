/**
 * Messages (D39): write a few words for the screens, every screen or some, for a minute to an hour;
 * the ones up now with their time left, each ended with one press, or all at once. The screen
 * shows the newest over its screen and goes back to where it was when the last one ends (W24).
 */
import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { api, keys, queryClient, useMessages, useScreens } from "../api";
import { HubError } from "../api/client";
import { MESSAGE_TEXT_MAX, MESSAGE_TITLE_MAX, type SendMessageBody } from "../api/types";
import { Button } from "../components/ui/button";
import { Chip, ChipButton } from "../components/ui/chip";
import { useConfirm } from "../components/ui/confirm";
import { TextArea, TextField } from "../components/ui/field";
import { List, Row } from "../components/ui/list";
import { Page, Section } from "../components/ui/page";
import { ListSkeleton } from "../components/ui/skeleton";
import { EmptyState, ErrorState } from "../components/ui/states";
import { useToast } from "../components/ui/toast";
import { errorMessage } from "../lib/errors";
import { DURATIONS, length, messageLine, sentWords, textProblem, titleProblem } from "../lib/messages";
import { useNow } from "../lib/useNow";
import { plural } from "../lib/utils";

const refresh = () =>
  Promise.all([
    queryClient.invalidateQueries({ queryKey: keys.messages }),
    // The screens' hold (their countdown) and their mirrors change with the messages.
    queryClient.invalidateQueries({ queryKey: keys.screens }),
  ]);

export default function MessagesPage() {
  return (
    <Page>
      <p className="text-body">
        A few words over every screen's display, or some screens', for as long as you choose. The screen goes back to where it was when
        the message ends.
      </p>
      <Write />
      <UpNow />
    </Page>
  );
}

function Write() {
  const toast = useToast();
  const screens = useScreens({});
  const [text, setText] = useState("");
  const [title, setTitle] = useState("");
  const [every, setEvery] = useState(true);
  const [chosen, setChosen] = useState<string[]>([]);
  const [secs, setSecs] = useState(60);
  const [refused, setRefused] = useState<{ key?: string; message: string } | null>(null);

  const send = useMutation({
    mutationFn: (b: SendMessageBody) => api.sendMessage(b),
    onSuccess: (m) => {
      setText("");
      setTitle("");
      setRefused(null);
      void refresh();
      toast.show(sentWords(m));
    },
    onError: (e) => {
      if (e instanceof HubError && e.status === 422 && (e.key === "text" || e.key === "title"))
        setRefused({ key: e.key, message: e.message });
      else toast.show(errorMessage(e), "error");
    },
  });

  const items = screens.data?.items ?? [];
  const tooLong = textProblem(text);
  const titleLong = titleProblem(title);
  const noScreen = !every && chosen.length === 0;
  const can = length(text) > 0 && !tooLong && !titleLong && !noScreen && !send.isPending;
  const fieldError = (key: string) => (refused?.key === key ? refused.message : null);

  const submit = () => {
    if (!can) return;
    send.mutate({
      text,
      ...(title.trim() ? { title } : {}),
      ...(every ? {} : { screens: chosen }),
      seconds: secs,
    });
  };

  return (
    <Section title="Write" id="write">
      <form
        className="grid gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <TextArea
          label="Message"
          value={text}
          rows={3}
          autoCapitalize="sentences"
          enterKeyHint="send"
          onChange={(e) => {
            setText(e.target.value);
            if (refused?.key === "text") setRefused(null);
          }}
          onKeyDown={(e) => {
            // Return sends, as the keyboard's Send key says; Shift and Return is a new line.
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              submit();
            }
          }}
          error={tooLong ?? fieldError("text")}
          hint={`${length(text)} of ${MESSAGE_TEXT_MAX} characters. The screen's font has Western European letters, digits and punctuation.`}
        />
        <TextField
          label="Title, if you want one"
          value={title}
          autoCapitalize="words"
          onChange={(e) => {
            setTitle(e.target.value);
            if (refused?.key === "title") setRefused(null);
          }}
          error={titleLong ?? fieldError("title")}
          hint={`Up to ${MESSAGE_TITLE_MAX} characters, shown in capitals above the message.`}
        />
        <fieldset className="grid gap-2">
          <legend className="pb-1.5 text-small font-bold text-ink">Screens</legend>
          <div className="flex flex-wrap gap-2">
            <Chip on={every} onChange={(on) => setEvery(on)}>
              Every screen
            </Chip>
            {!every &&
              items.map((w) => (
                <Chip
                  key={w.slug}
                  on={chosen.includes(w.slug)}
                  onChange={(on) => setChosen((c) => (on ? [...c, w.slug] : c.filter((s) => s !== w.slug)))}
                >
                  {w.name}
                </Chip>
              ))}
          </div>
          {every ? (
            <p className="text-small text-mute">Every screen, and any screen claimed while it is up.</p>
          ) : noScreen ? (
            <p className="text-small text-mute">Choose at least one screen.</p>
          ) : null}
        </fieldset>
        <fieldset className="grid gap-2">
          <legend className="pb-1.5 text-small font-bold text-ink">For</legend>
          <div className="flex flex-wrap gap-2">
            {DURATIONS.map((d) => (
              <ChipButton key={d.secs} current={secs === d.secs} onClick={() => setSecs(d.secs)}>
                {d.label}
              </ChipButton>
            ))}
          </div>
        </fieldset>
        <div>
          <Button type="submit" disabled={!can}>
            {send.isPending ? "Sending" : "Send"}
          </Button>
        </div>
      </form>
    </Section>
  );
}

function UpNow() {
  const messages = useMessages();
  const now = useNow(1000);
  const toast = useToast();
  const confirm = useConfirm();
  const end = useMutation({
    mutationFn: (id: number) => api.endMessage(id),
    onSuccess: () => {
      void refresh();
      toast.show("Ended");
    },
    onError: (e) => toast.show(errorMessage(e), "error"),
  });
  const endAll = useMutation({
    mutationFn: () => api.endMessages(),
    onSuccess: (r) => {
      void refresh();
      toast.show(`Ended ${plural(r.ended, "message")}`);
    },
    onError: (e) => toast.show(errorMessage(e), "error"),
  });
  // One that ran out between two reads is not listed with 0 s left.
  const up = (messages.data ?? []).filter((m) => Date.parse(m.until) > now);

  return (
    <Section
      title="Up now"
      id="up-now"
      action={
        up.length > 1 ? (
          <Button
            variant="secondary"
            small
            disabled={endAll.isPending}
            onClick={async () => {
              const ok = await confirm({
                title: `End all ${up.length} messages?`,
                body: "Every screen goes back to where it was.",
                confirmLabel: "End all",
              });
              if (ok) endAll.mutate();
            }}
          >
            End all
          </Button>
        ) : undefined
      }
    >
      {messages.isPending ? (
        <ListSkeleton rows={2} />
      ) : messages.isError ? (
        <ErrorState error={messages.error} onRetry={() => void messages.refetch()} />
      ) : up.length === 0 ? (
        <EmptyState>No message is up. The screens show their pages.</EmptyState>
      ) : (
        <List label="Messages up now">
          {up.map((m) => (
            <Row
              key={m.id}
              title={m.title ? `${m.title.toUpperCase()}: ${m.text}` : m.text}
              subtitle={messageLine(m, now)}
              trailing={
                <Button variant="secondary" small disabled={end.isPending} onClick={() => end.mutate(m.id)}>
                  End
                </Button>
              }
            />
          ))}
        </List>
      )}
    </Section>
  );
}
