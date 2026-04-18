import { describe, it, expect } from "vitest";
import { render, screen } from "@testing-library/react";
import { SafeMathMessage } from "./SafeMathMessage";

describe("SafeMathMessage", () => {
  it("renders plain text", () => {
    render(<SafeMathMessage content="Hello **world**" />);
    expect(screen.getByText("world")).toBeInTheDocument();
  });

  it("does not treat script tags as HTML", () => {
    const evil = 'Text `<script>alert(1)</script>` more';
    const { container } = render(<SafeMathMessage content={evil} />);
    expect(container.querySelector("script")).toBeNull();
  });
});
