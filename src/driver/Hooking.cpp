// SPDX-License-Identifier: AGPL-3.0-only

#include "Hooking.h"

std::mutex IHook::hooksMutex;
std::map<std::string, IHook *> IHook::hooks;

bool IHook::Exists(const std::string &name)
{
	std::lock_guard<std::mutex> lock(hooksMutex);
	return hooks.find(name) != hooks.end();
}

void IHook::Register(IHook *hook)
{
	std::lock_guard<std::mutex> lock(hooksMutex);
	hooks[hook->name] = hook;
}

void IHook::Unregister(IHook *hook)
{
	std::lock_guard<std::mutex> lock(hooksMutex);
	hooks.erase(hook->name);
}

void IHook::DestroyAll()
{
	std::lock_guard<std::mutex> lock(hooksMutex);
	for (auto &hook : hooks)
	{
		hook.second->Destroy();
	}
	hooks.clear();
}
