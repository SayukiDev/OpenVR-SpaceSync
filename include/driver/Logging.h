// SPDX-License-Identifier: AGPL-3.0-only

#pragma once

#include <cstdio>
#include <ctime>

extern FILE *LogFile;

void OpenLogFile();
void CloseLogFile();

tm TimeForLog();
void LogFlush();

#ifdef __GNUC__
__attribute__((format(printf, 1, 2)))
#endif
void LogWrite(const char *fmt, ...);

#ifndef LOG
#define LOG(fmt, ...) LogWrite(fmt __VA_OPT__(,) __VA_ARGS__)
#endif

#define TRACE(...) {}

#ifndef TRACE
#define TRACE LOG
#endif
