import 'package:flutter/material.dart';

/// Aegis AI approved design palette (Rules.md RULE-081).
abstract final class AegisColors {
  static const Color obsidian = Color(0xFF0B0F17);
  static const Color slate = Color(0xFF131A26);
  static const Color border = Color(0xFF222E42);
  static const Color cyan = Color(0xFF00E5FF);
  static const Color amber = Color(0xFFF59E0B);
  static const Color crimson = Color(0xFFEF4444);
  static const Color emerald = Color(0xFF10B981);
  static const Color white = Color(0xFFFFFFFF);
  static const Color muted = Color(0xFF94A3B8);
}

ThemeData buildAegisTheme() {
  return ThemeData(
    brightness: Brightness.dark,
    scaffoldBackgroundColor: AegisColors.obsidian,
    colorScheme: const ColorScheme.dark(
      primary: AegisColors.cyan,
      secondary: AegisColors.amber,
      error: AegisColors.crimson,
      surface: AegisColors.slate,
      onPrimary: AegisColors.obsidian,
      onSurface: AegisColors.white,
    ),
    cardColor: AegisColors.slate,
    appBarTheme: const AppBarTheme(
      backgroundColor: AegisColors.slate,
      foregroundColor: AegisColors.white,
      elevation: 0,
    ),
    useMaterial3: true,
  );
}
