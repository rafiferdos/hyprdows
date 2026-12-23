"use client";

import { BouncyAccordion } from "@/components/motion/bouncy-accordion";
import { questions } from "@/lib/site";

const items = questions.map((x, i) => ({ id: `q${i + 1}`, title: x.q, description: x.a }));

export function Faq() {
  return (
    <BouncyAccordion
      items={items}
      defaultValue="q1"
      // questions wrap instead of being cut off
      classNames={{ title: "overflow-visible whitespace-normal py-4 text-lg", description: "max-w-[62ch] text-base leading-7 text-[#c3c5cf]" }}
    />
  );
}
