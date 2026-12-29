import { defineConfig } from "@playwright/test";
import base from "./playwright.config";

export default defineConfig({ ...base, projects: [{ name: "shots", testMatch: "shots.ts" }], reporter: "line" });
