# SFT-006 — Themes, wallpapers, motion and panel effects

| | |
| --- | --- |
| Covers | INC-006, INC-014 · `workspace-layout`, `ai/anime-background.ts` |
| Platforms | All |
| Gate | ☐ Pass ☐ Fail ☐ Skipped · Stable |
| Evidence | Tester ____ · Date ____ · Platform/build ____ |

**What this proves:** visual customization works and respects the operating system's reduce-motion setting.

## Preconditions
- SFT-003 and SFT-005 complete.

## Test sequence
1. **Do:** In Settings → Appearance switch between "Ember" and "Anime — Sakura Twilight".
   **Expect:** The whole UI, including rails and editor, changes theme without losing panel state.
2. **Do:** Change "Panel opacity", "Color mode" and "Projects background"/wallpaper.
   **Expect:** Changes apply live; Light, Dark and "Keep current" each behave as named.
3. **Do:** Set "Animations" to Follow system, then On, then Off.
   **Expect:** On enables animated popovers/menus/toasts; Off disables them; Follow system tracks the OS setting.
4. **Do:** With OS reduce-motion enabled and Hato set to Follow system, open a menu and a toast.
   **Expect:** No motion animation is shown.
5. **Do:** Change "Activity animation" between Fluid 60, Smooth 30, Balanced 15 and Low 8 FPS.
   **Expect:** Activity indicators visibly change update rate and remain readable.
6. **Do:** Change "Background motion" and "Panel effects" (Full/Reduced/Flat).
   **Expect:** Effects change accordingly; no glass/panel artifacts remain after switching.
7. **Do:** Restart the app.
   **Expect:** All appearance and motion choices persist.

## Variants
- macOS: verify vibrancy/glass over a wallpaper; Windows: verify Direct3D rendering of effects.

## Known limits
- Large gradients/shadows can still cost GPU; see SFT-063.
