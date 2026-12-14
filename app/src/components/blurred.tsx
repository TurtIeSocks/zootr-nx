import { type ReactNode, useState } from "react";

/** Props for {@link Blurred}. */
interface BlurredProps {
  /** The reveal button's name. */
  label: string;
  children: ReactNode;
}

/** `children` blurred and out of reach until a click reveals them. */
export function Blurred({ label, children }: BlurredProps) {
  const [shown, setShown] = useState(false);

  if (shown) return children;

  return (
    <span className="relative inline-block align-bottom">
      <span inert className="select-none blur-sm">
        {children}
      </span>
      <button
        type="button"
        aria-label={label}
        className="absolute inset-0 cursor-pointer rounded-sm"
        onClick={() => setShown(true)}
      />
    </span>
  );
}
