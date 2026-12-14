import type { FormEvent, ReactNode } from "react";
import { RequestError } from "@/components/request-error";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useRequest } from "@/lib/request";

/** Props for {@link BasicDialog}. */
interface BasicDialogProps {
  open: boolean;
  /** Called when it asks to close: Escape, a click outside, Cancel. */
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  children: ReactNode;
}

/** A dialog with a title, a line saying what it's for, and its body. */
export function BasicDialog({
  open,
  onClose,
  title,
  description,
  children,
}: BasicDialogProps) {
  return (
    <Dialog open={open} onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          {description && <DialogDescription>{description}</DialogDescription>}
        </DialogHeader>
        {children}
      </DialogContent>
    </Dialog>
  );
}

/** Props for {@link CancelFooter}. */
interface CancelFooterProps {
  /** What the closing button says. */
  cancel?: string;
  /** An action set apart at the footer's start. */
  start?: ReactNode;
  /** The actions after Cancel. */
  children: ReactNode;
}

/** A dialog's foot: Cancel, which closes it, then its actions. */
export function CancelFooter({
  cancel = "Cancel",
  start,
  children,
}: CancelFooterProps) {
  return (
    <DialogFooter className="pt-1">
      {start}
      <DialogClose asChild>
        <Button type="button" variant="ghost">
          {cancel}
        </Button>
      </DialogClose>
      {children}
    </DialogFooter>
  );
}

/** Props for {@link RequestForm}. */
interface RequestFormProps {
  /** Runs through the request around the form when it's sent. */
  onSubmit: () => Promise<unknown>;
  /** What the submit button says. */
  submit?: string;
  /** Holds the submit button off, beside while the request runs. */
  disabled?: boolean;
  /** An action set apart at the footer's start. */
  start?: ReactNode;
  children: ReactNode;
}

/** A dialog's form, sent through the request around it: its fields, why
 * the request failed, then Cancel and the submit button, which waits
 * while the request runs. */
export function RequestForm({
  onSubmit,
  submit = "Save",
  disabled,
  start,
  children,
}: RequestFormProps) {
  const { run } = useRequest();

  const send = (e: FormEvent) => {
    e.preventDefault();
    run(onSubmit);
  };

  return (
    <form className="flex flex-col gap-4" onSubmit={send}>
      {children}
      <RequestError />
      <CancelFooter start={start}>
        <SubmitButton disabled={disabled}>{submit}</SubmitButton>
      </CancelFooter>
    </form>
  );
}

/** The form's submit button, held off while the request runs. Subscribes
 * to the request. */
function SubmitButton({
  disabled,
  children,
}: {
  disabled?: boolean;
  children: ReactNode;
}) {
  const { busy } = useRequest();

  return (
    <Button type="submit" disabled={busy || disabled}>
      {children}
    </Button>
  );
}
