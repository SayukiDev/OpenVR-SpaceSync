// SPDX-License-Identifier: AGPL-3.0-only
// Added by Shinyflvres, 2026-09-26. Part of SpaceSync, a modified version of OpenVR-SpaceOverride by Nyabsi (AGPL-3.0). See NOTICE.md

#pragma once

namespace loc
{
	// Ukrainian keeps index 3 so profiles saved by earlier builds of this fork stay valid;
	// upstream's Korean (3 there) is 4 here.
	enum class Lang { English = 0, Japanese = 1, Chinese = 2, Ukrainian = 3, Korean = 4 };
	constexpr int kLangCount = 5;

	void SetLanguage(Lang lang);
	Lang Current();
	const char* tr(const char* english);
}
