import { useState } from "react";

export function useHeaderNotice() {
  const [notice, setNotice] = useState<string | null>(null);
  const tell = (text: string) => {
    setNotice(text);
    setTimeout(() => setNotice((current) => (current === text ? null : current)), 3000);
  };
  const shown = notice && (
    <span role="status" className="truncate text-meta text-muted-foreground">
      {notice}
    </span>
  );
  return { tell, shown };
}
