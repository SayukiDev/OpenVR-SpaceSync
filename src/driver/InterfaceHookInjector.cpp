// SPDX-License-Identifier: AGPL-3.0-only

#include "Logging.h"
#include "Hooking.h"
#include "InterfaceHookInjector.h"
#include "ServerTrackedDeviceProvider.h"
#include "Main.h"

static Hook<void*(*)(void*, const char *, vr::EVRInitError *)>
	GetGenericInterfaceHook("IVRDriverContext::GetGenericInterface");

static Hook<void(*)(void*, uint32_t, const vr::DriverPose_t &, uint32_t)>
	TrackedDevicePoseUpdatedHook005("IVRServerDriverHost005::TrackedDevicePoseUpdated");

static Hook<void(*)(void*, uint32_t, const vr::DriverPose_t &, uint32_t)>
	TrackedDevicePoseUpdatedHook006("IVRServerDriverHost006::TrackedDevicePoseUpdated");

static void ForwardPose(reference::SendFn originalFunc, void* _this, uint32_t unWhichDevice, const vr::DriverPose_t &newPose, uint32_t unPoseStructSize)
{
	if (sizeof(vr::DriverPose_t) != unPoseStructSize)
	{
		originalFunc(_this, unWhichDevice, newPose, unPoseStructSize);
		return;
	}
	auto pose = newPose;
	uint64_t token = g_server.BeginReferencePose(unWhichDevice, newPose, _this, originalFunc);
	if (g_server.HandleDevicePoseUpdated(unWhichDevice, pose))
	{
		originalFunc(_this, unWhichDevice, pose, unPoseStructSize);
	}
	if (token != 0)
		g_server.EndReferencePose(unWhichDevice, token, pose);
}

static void DetourTrackedDevicePoseUpdated005(void* _this, uint32_t unWhichDevice, const vr::DriverPose_t &newPose, uint32_t unPoseStructSize)
{
	ForwardPose(TrackedDevicePoseUpdatedHook005.originalFunc, _this, unWhichDevice, newPose, unPoseStructSize);
}

static void DetourTrackedDevicePoseUpdated006(void* _this, uint32_t unWhichDevice, const vr::DriverPose_t &newPose, uint32_t unPoseStructSize)
{
	ForwardPose(TrackedDevicePoseUpdatedHook006.originalFunc, _this, unWhichDevice, newPose, unPoseStructSize);
}

static void HookHostInterface(const char *pchInterfaceVersion, void *interfacePtr)
{
	if (!pchInterfaceVersion || !interfacePtr)
		return;

	std::string iface(pchInterfaceVersion);
	if (iface == "IVRServerDriverHost_005")
	{
		if (!IHook::Exists(TrackedDevicePoseUpdatedHook005.name))
		{
			if (TrackedDevicePoseUpdatedHook005.CreateHookInObjectVTable(interfacePtr, 1, (void *)&DetourTrackedDevicePoseUpdated005))
				IHook::Register(&TrackedDevicePoseUpdatedHook005);
		}
	}
	else if (iface == "IVRServerDriverHost_006")
	{
		if (!IHook::Exists(TrackedDevicePoseUpdatedHook006.name))
		{
			if (TrackedDevicePoseUpdatedHook006.CreateHookInObjectVTable(interfacePtr, 1, (void *)&DetourTrackedDevicePoseUpdated006))
				IHook::Register(&TrackedDevicePoseUpdatedHook006);
		}
	}
}

static void *DetourGetGenericInterface(void* _this, const char *pchInterfaceVersion, vr::EVRInitError *peError)
{
	TRACE("ServerTrackedDeviceProvider::DetourGetGenericInterface(%s)", pchInterfaceVersion ? pchInterfaceVersion : "(null)");
	auto originalInterface = GetGenericInterfaceHook.originalFunc(_this, pchInterfaceVersion, peError);
	HookHostInterface(pchInterfaceVersion, originalInterface);
	return originalInterface;
}

void InjectHooks(vr::IVRDriverContext *pDriverContext)
{
	if (!pDriverContext)
		return;

#ifdef _WIN32
	auto err = MH_Initialize();
	if (err != MH_OK)
	{
		LOG("MH_Initialize error: %s", MH_StatusToString(err));
		return;
	}
#endif

	// Hook both host interface versions up front so drivers that loaded before us
	// (whether on IVRServerDriverHost_005 or _006) are intercepted too.
	for (const char *ver : { "IVRServerDriverHost_005", "IVRServerDriverHost_006" })
	{
		vr::EVRInitError hostErr = vr::VRInitError_None;
		void *host = pDriverContext->GetGenericInterface(ver, &hostErr);
		if (host && hostErr == vr::VRInitError_None)
			HookHostInterface(ver, host);
	}

	if (GetGenericInterfaceHook.CreateHookInObjectVTable(pDriverContext, 0, (void *)&DetourGetGenericInterface))
		IHook::Register(&GetGenericInterfaceHook);
}

void DisableHooks()
{
	IHook::DestroyAll();
#ifdef _WIN32
	MH_Uninitialize();
#endif
}