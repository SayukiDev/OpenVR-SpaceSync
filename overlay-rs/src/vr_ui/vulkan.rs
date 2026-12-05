// SPDX-License-Identifier: AGPL-3.0-only
// Vulkan offscreen image & OpenVR TextureType_Vulkan uploader via ash.

use std::ffi::CString;

use anyhow::{Result, bail};
use ash::vk;
use openvr_sys as sys;

use crate::openvr_session::OpenVrSession;

pub struct VulkanOverlayBridge {
    _entry: ash::Entry,
    instance: ash::Instance,
    physical_device: vk::PhysicalDevice,
    device: ash::Device,
    queue_family: u32,
    queue: vk::Queue,
    command_pool: vk::CommandPool,
    command_buffer: vk::CommandBuffer,
    fence: vk::Fence,

    width: u32,
    height: u32,
    image: vk::Image,
    image_memory: vk::DeviceMemory,
    staging_buffer: vk::Buffer,
    staging_memory: vk::DeviceMemory,
    staging_ptr: *mut u8,
    image_initialized: bool,
}

impl VulkanOverlayBridge {
    pub fn new(vr: &OpenVrSession, width: u32, height: u32) -> Result<Self> {
        let entry = unsafe { ash::Entry::load()? };

        let inst_ext_names: Vec<CString> = vr
            .required_vulkan_instance_extensions()
            .into_iter()
            .filter_map(|s| CString::new(s).ok())
            .collect();
        let inst_ext_ptrs: Vec<*const i8> = inst_ext_names.iter().map(|s| s.as_ptr()).collect();

        let app_name = CString::new("SpaceSync")?;
        let app_info = vk::ApplicationInfo::default()
            .application_name(&app_name)
            .api_version(vk::make_api_version(0, 1, 1, 0));
        let create_info = vk::InstanceCreateInfo::default()
            .application_info(&app_info)
            .enabled_extension_names(&inst_ext_ptrs);

        let instance = unsafe { entry.create_instance(&create_info, None)? };
        let phys_devices = unsafe { instance.enumerate_physical_devices()? };
        let physical_device = phys_devices
            .iter()
            .copied()
            .find(|&pd| {
                let props = unsafe { instance.get_physical_device_properties(pd) };
                props.device_type == vk::PhysicalDeviceType::DISCRETE_GPU
            })
            .or_else(|| phys_devices.first().copied())
            .ok_or_else(|| anyhow::anyhow!("No Vulkan physical device found"))?;

        let queue_families =
            unsafe { instance.get_physical_device_queue_family_properties(physical_device) };
        let queue_family = queue_families
            .iter()
            .enumerate()
            .find(|(_, q)| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .map(|(i, _)| i as u32)
            .ok_or_else(|| anyhow::anyhow!("No graphics queue family"))?;

        let dev_ext_names: Vec<CString> = vr
            .required_vulkan_device_extensions(
                vk::Handle::as_raw(physical_device) as usize as *mut sys::VkPhysicalDevice_T
            )
            .into_iter()
            .filter_map(|s| CString::new(s).ok())
            .collect();
        let dev_ext_ptrs: Vec<*const i8> = dev_ext_names.iter().map(|s| s.as_ptr()).collect();

        let priorities = [1.0f32];
        let queue_info = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(queue_family)
            .queue_priorities(&priorities)];
        let dev_info = vk::DeviceCreateInfo::default()
            .queue_create_infos(&queue_info)
            .enabled_extension_names(&dev_ext_ptrs);

        let device = unsafe { instance.create_device(physical_device, &dev_info, None)? };
        let queue = unsafe { device.get_device_queue(queue_family, 0) };

        let pool_info = vk::CommandPoolCreateInfo::default()
            .queue_family_index(queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);
        let command_pool = unsafe { device.create_command_pool(&pool_info, None)? };
        let alloc_info = vk::CommandBufferAllocateInfo::default()
            .command_pool(command_pool)
            .level(vk::CommandBufferLevel::PRIMARY)
            .command_buffer_count(1);
        let command_buffer = unsafe { device.allocate_command_buffers(&alloc_info)? }[0];
        let fence = unsafe {
            device.create_fence(
                &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                None,
            )?
        };

        let (image, image_memory, staging_buffer, staging_memory, staging_ptr) =
            create_target(&instance, physical_device, &device, width, height)?;

        Ok(Self {
            _entry: entry,
            instance,
            physical_device,
            device,
            queue_family,
            queue,
            command_pool,
            command_buffer,
            fence,
            width,
            height,
            image,
            image_memory,
            staging_buffer,
            staging_memory,
            staging_ptr,
            image_initialized: false,
        })
    }

    pub fn upload_and_submit(
        &mut self,
        vr: &OpenVrSession,
        rgba: &[u8],
        width: u32,
        height: u32,
    ) -> Result<()> {
        if width == 0 || height == 0 || rgba.len() < (width * height * 4) as usize {
            return Ok(());
        }
        if width != self.width || height != self.height {
            self.recreate_target(width, height)?;
        }

        let byte_len = (width * height * 4) as usize;
        unsafe {
            self.device.wait_for_fences(&[self.fence], true, u64::MAX)?;
            self.device.reset_fences(&[self.fence])?;
            std::ptr::copy_nonoverlapping(rgba.as_ptr(), self.staging_ptr, byte_len);

            self.device
                .reset_command_buffer(self.command_buffer, vk::CommandBufferResetFlags::empty())?;
            self.device.begin_command_buffer(
                self.command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;

            let subresource = vk::ImageSubresourceRange {
                aspect_mask: vk::ImageAspectFlags::COLOR,
                base_mip_level: 0,
                level_count: 1,
                base_array_layer: 0,
                layer_count: 1,
            };

            let old_layout = if self.image_initialized {
                vk::ImageLayout::TRANSFER_SRC_OPTIMAL
            } else {
                vk::ImageLayout::UNDEFINED
            };
            let to_dst = vk::ImageMemoryBarrier::default()
                .old_layout(old_layout)
                .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.image)
                .subresource_range(subresource)
                .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE);
            self.device.cmd_pipeline_barrier(
                self.command_buffer,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_dst],
            );

            let region = vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D {
                    width,
                    height,
                    depth: 1,
                });
            self.device.cmd_copy_buffer_to_image(
                self.command_buffer,
                self.staging_buffer,
                self.image,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                &[region],
            );

            let to_src = vk::ImageMemoryBarrier::default()
                .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                .new_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(self.image)
                .subresource_range(subresource)
                .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ);
            self.device.cmd_pipeline_barrier(
                self.command_buffer,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[to_src],
            );

            self.device.end_command_buffer(self.command_buffer)?;

            let cmd_bufs = [self.command_buffer];
            let submit = [vk::SubmitInfo::default().command_buffers(&cmd_bufs)];
            self.device.queue_submit(self.queue, &submit, self.fence)?;
            self.device.wait_for_fences(&[self.fence], true, u64::MAX)?;
            self.image_initialized = true;
        }

        let mut tex_data = sys::VRVulkanTextureData_t {
            m_nImage: vk::Handle::as_raw(self.image),
            m_pDevice: vk::Handle::as_raw(self.device.handle()) as usize as *mut sys::VkDevice_T,
            m_pPhysicalDevice: vk::Handle::as_raw(self.physical_device) as usize
                as *mut sys::VkPhysicalDevice_T,
            m_pInstance: vk::Handle::as_raw(self.instance.handle()) as usize
                as *mut sys::VkInstance_T,
            m_pQueue: vk::Handle::as_raw(self.queue) as usize as *mut sys::VkQueue_T,
            m_nQueueFamilyIndex: self.queue_family,
            m_nWidth: width,
            m_nHeight: height,
            m_nFormat: vk::Format::R8G8B8A8_SRGB.as_raw() as u32,
            m_nSampleCount: 1,
        };
        vr.submit_vulkan_texture(&mut tex_data)
    }

    fn recreate_target(&mut self, width: u32, height: u32) -> Result<()> {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.unmap_memory(self.staging_memory);
            self.device.destroy_buffer(self.staging_buffer, None);
            self.device.free_memory(self.staging_memory, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.image_memory, None);
        }
        let (image, image_memory, staging_buffer, staging_memory, staging_ptr) =
            create_target(&self.instance, self.physical_device, &self.device, width, height)?;
        self.width = width;
        self.height = height;
        self.image = image;
        self.image_memory = image_memory;
        self.staging_buffer = staging_buffer;
        self.staging_memory = staging_memory;
        self.staging_ptr = staging_ptr;
        self.image_initialized = false;
        Ok(())
    }
}

impl Drop for VulkanOverlayBridge {
    fn drop(&mut self) {
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.unmap_memory(self.staging_memory);
            self.device.destroy_buffer(self.staging_buffer, None);
            self.device.free_memory(self.staging_memory, None);
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.image_memory, None);
            self.device.destroy_fence(self.fence, None);
            self.device.destroy_command_pool(self.command_pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

fn find_memory_type(
    instance: &ash::Instance,
    pd: vk::PhysicalDevice,
    type_bits: u32,
    props: vk::MemoryPropertyFlags,
) -> Result<u32> {
    let mem = unsafe { instance.get_physical_device_memory_properties(pd) };
    for i in 0..mem.memory_type_count {
        if (type_bits & (1 << i)) != 0
            && mem.memory_types[i as usize].property_flags.contains(props)
        {
            return Ok(i);
        }
    }
    bail!("No suitable Vulkan memory type")
}

fn create_target(
    instance: &ash::Instance,
    pd: vk::PhysicalDevice,
    device: &ash::Device,
    width: u32,
    height: u32,
) -> Result<(
    vk::Image,
    vk::DeviceMemory,
    vk::Buffer,
    vk::DeviceMemory,
    *mut u8,
)> {
    let img_info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(vk::Format::R8G8B8A8_SRGB)
        .extent(vk::Extent3D {
            width,
            height,
            depth: 1,
        })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::OPTIMAL)
        .usage(vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC | vk::ImageUsageFlags::SAMPLED)
        .initial_layout(vk::ImageLayout::UNDEFINED);

    let image = unsafe { device.create_image(&img_info, None)? };
    let img_req = unsafe { device.get_image_memory_requirements(image) };
    let img_mem_idx = find_memory_type(
        instance,
        pd,
        img_req.memory_type_bits,
        vk::MemoryPropertyFlags::DEVICE_LOCAL,
    )?;
    let image_memory = unsafe {
        device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(img_req.size)
                .memory_type_index(img_mem_idx),
            None,
        )?
    };
    unsafe { device.bind_image_memory(image, image_memory, 0)? };

    let buf_size = u64::from(width) * u64::from(height) * 4;
    let buf_info = vk::BufferCreateInfo::default()
        .size(buf_size)
        .usage(vk::BufferUsageFlags::TRANSFER_SRC)
        .sharing_mode(vk::SharingMode::EXCLUSIVE);
    let staging_buffer = unsafe { device.create_buffer(&buf_info, None)? };
    let buf_req = unsafe { device.get_buffer_memory_requirements(staging_buffer) };
    let buf_mem_idx = find_memory_type(
        instance,
        pd,
        buf_req.memory_type_bits,
        vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
    )?;
    let staging_memory = unsafe {
        device.allocate_memory(
            &vk::MemoryAllocateInfo::default()
                .allocation_size(buf_req.size)
                .memory_type_index(buf_mem_idx),
            None,
        )?
    };
    unsafe { device.bind_buffer_memory(staging_buffer, staging_memory, 0)? };
    let staging_ptr = unsafe {
        device.map_memory(staging_memory, 0, buf_size, vk::MemoryMapFlags::empty())?
    }
    .cast::<u8>();

    Ok((image, image_memory, staging_buffer, staging_memory, staging_ptr))
}
