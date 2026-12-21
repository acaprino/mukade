import * as React from 'react';
import { Column, ScrollArea, Separator, Sheet, SheetContent, SheetFooter, SheetHeader, SheetTitle } from '@acaprino/sigrid/primitives';

export interface OverlayInspectorProps {
  title: string;
  open: boolean;
  onOpenChange(open: boolean): void;
  /** Optional predicate controlling whether Escape closes the sheet directly (defaults to when focus is inside the sheet and not in a text input). */
  closesOnEscape?: () => boolean;
  footer?: React.ReactNode;
  children?: React.ReactNode;
}

const TEXT_FIELD = 'textarea, input:not([type="checkbox"], [type="radio"], [type="button"], [type="submit"], [type="reset"], [type="range"], [type="file"], [type="color"], [type="image"])';

function defaultClosesOnEscape(): boolean {
  const active = document.activeElement;
  if (!(active instanceof Element)) return false;
  if (!active.closest('[data-inspector-form="drawer"]')) return false;
  if (active.matches(TEXT_FIELD) && (active as HTMLInputElement | HTMLTextAreaElement).value !== '') return false;
  if (active.closest('[role="menu"], [role="listbox"], [role="combobox"][aria-expanded="true"]')) return false;
  return true;
}

export function OverlayInspector({ title, open, onOpenChange, closesOnEscape, footer, children }: OverlayInspectorProps) {
  return (
    <Sheet
      open={open}
      modal={false}
      disablePointerDismissal
      closesOnEscape={closesOnEscape ?? defaultClosesOnEscape}
      onOpenChange={next => { if (!next) onOpenChange(false); }}
    >
      <SheetContent
        side="right"
        width="sm"
        showCloseButton
        initialFocus={false}
        data-inspector-form="drawer"
      >
        <SheetHeader>
          <SheetTitle>{title}</SheetTitle>
        </SheetHeader>
        <Separator decorative />
        <Column fill>
          <ScrollArea aria-label={title}>
            <Column pad="md" gap="md">
              {children}
            </Column>
          </ScrollArea>
        </Column>
        {footer ? (
          <>
            <Separator decorative />
            <SheetFooter>{footer}</SheetFooter>
          </>
        ) : null}
      </SheetContent>
    </Sheet>
  );
}
