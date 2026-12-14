import { Button } from "@/components/ui/button";
import { Popover, PopoverContent } from "@/components/ui/popover";
import { useRef, useState, type ReactNode } from "react";
import { errorMessage } from "../../api";
import { ReferenceChip } from "./ReferenceChip";

export function MissingFileChip({
  relink,
  children,
}: {
  relink: () => Promise<void>;
  children: ReactNode;
}) {
  const anchor = useRef<HTMLSpanElement>(null);
  const [error, setError] = useState<string | null>(null);
  const choose = () => {
    setError(null);
    relink().catch((e) => setError(errorMessage(e)));
  };
  return (
    <>
      <span ref={anchor}>
        <ReferenceChip
          title="Choose another file"
          className="text-muted-foreground"
          onOpen={choose}
        >
          {children} (Missing)
        </ReferenceChip>
      </span>
      <Popover open={error !== null} onOpenChange={(open) => !open && setError(null)}>
        <PopoverContent anchor={anchor} align="end">
          <p>{error}</p>
          <div className="flex justify-end">
            <Button onClick={choose}>Choose another</Button>
          </div>
        </PopoverContent>
      </Popover>
    </>
  );
}
