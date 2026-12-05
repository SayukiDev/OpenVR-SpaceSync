// SPDX-License-Identifier: AGPL-3.0-only
// Modified by Shinyflvres, 2026-08-23. Part of SpaceSync, a modified version of OpenVR-SpaceOverride by Nyabsi (AGPL-3.0). See NOTICE.md

#define _CRT_SECURE_NO_DEPRECATE
#include "Logging.h"
#include "Platform.h"
#include <chrono>
#include <cstdarg>
#include <mutex>

FILE *LogFile = nullptr;
static std::mutex g_logMutex;

void OpenLogFile()
{
	std::lock_guard<std::mutex> lock(g_logMutex);
	if (LogFile && LogFile != stderr)
	{
		fclose(LogFile);
		LogFile = nullptr;
	}
#ifdef _WIN32
	LogFile = fopen("spacesync_driver.log", "a");
#else
	LogFile = fopen((platform::DataDir() + "/spacesync_driver.log").c_str(), "ae");
#endif
	if (LogFile == nullptr)
	{
		LogFile = stderr;
	}
}

void CloseLogFile()
{
	std::lock_guard<std::mutex> lock(g_logMutex);
	if (LogFile && LogFile != stderr)
	{
		fclose(LogFile);
	}
	LogFile = nullptr;
}

tm TimeForLog()
{
	auto now = std::chrono::system_clock::now();
	auto nowTime = std::chrono::system_clock::to_time_t(now);
	tm value = {};
	localtime_s(&value, &nowTime);
	return value;
}

void LogFlush()
{
	std::lock_guard<std::mutex> lock(g_logMutex);
	fflush(LogFile ? LogFile : stderr);
}

void LogWrite(const char *fmt, ...)
{
	tm logNow = TimeForLog();
	std::lock_guard<std::mutex> lock(g_logMutex);
	FILE *out = LogFile ? LogFile : stderr;
	fprintf(out, "[%02d:%02d:%02d] ", logNow.tm_hour, logNow.tm_min, logNow.tm_sec);
	va_list args;
	va_start(args, fmt);
	vfprintf(out, fmt, args);
	va_end(args);
	fputc('\n', out);
	fflush(out);
}