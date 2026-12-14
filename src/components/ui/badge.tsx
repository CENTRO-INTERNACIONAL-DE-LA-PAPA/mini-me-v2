import { mergeProps } from "@base-ui/react/merge-props";
import { useRender } from "@base-ui/react/use-render";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const badgeVariants = cva(
  "group/badge inline-flex h-6 w-fit shrink-0 items-center justify-center gap-1 overflow-hidden rounded-full border border-transparent px-2.5 text-control font-normal whitespace-nowrap transition-colors duration-150 ease-out focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring has-data-[icon=inline-end]:pr-1.5 has-data-[icon=inline-start]:pl-1.5 aria-invalid:border-destructive [&>svg]:pointer-events-none [&>svg]:size-3.25!",
  {
    variants: {
      variant: {
        default: "bg-primary text-primary-foreground",
        secondary:
          "border-border bg-muted text-foreground [a]:hover:bg-surface-3 [button]:hover:bg-surface-3",
        destructive: "border-border bg-card text-destructive",
        outline:
          "border-card-edge bg-card text-foreground [a]:hover:bg-press-hover [button]:hover:bg-press-hover",
        ghost: "text-ink-2 hover:bg-accent",
        link: "px-0 text-foreground hover:opacity-70",
        // A Mini-Me's chip or name tag: its tint with its ink, from the `--mm-*` variables
        // `surfaceStyle` sets; neutral without them.
        "mini-me": "bg-tint text-(--mm-ink,var(--ink-2))",
      },
    },
    defaultVariants: {
      variant: "default",
    },
  },
);

function Badge({
  className,
  variant = "default",
  render,
  ...props
}: useRender.ComponentProps<"span"> & VariantProps<typeof badgeVariants>) {
  return useRender({
    defaultTagName: "span",
    props: mergeProps<"span">(
      {
        className: cn(badgeVariants({ variant }), className),
      },
      props,
    ),
    render,
    state: {
      slot: "badge",
      variant,
    },
  });
}

export { Badge, badgeVariants };
