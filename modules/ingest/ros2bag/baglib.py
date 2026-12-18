"""Small generic helpers over rosbag2_py: open any storage, inventory, typed message iteration."""

import os
import yaml
import rosbag2_py
from rclpy.serialization import deserialize_message
from rosidl_runtime_py.utilities import get_message

IMAGE_TYPES = ('sensor_msgs/msg/Image', 'sensor_msgs/msg/CompressedImage', 'foxglove_msgs/msg/CompressedVideo')
KINDS = {
    'sensor_msgs/msg/Image': 'camera',
    'sensor_msgs/msg/CompressedImage': 'camera',
    'foxglove_msgs/msg/CompressedVideo': 'camera',
    'sensor_msgs/msg/PointCloud2': 'lidar',
    'sensor_msgs/msg/LaserScan': 'lidar_2d',
    'sensor_msgs/msg/Imu': 'imu',
    'sensor_msgs/msg/NavSatFix': 'gnss',
    'nav_msgs/msg/Odometry': 'odometry',
    'sensor_msgs/msg/CameraInfo': 'camera_info',
    'tf2_msgs/msg/TFMessage': 'tf',
}


def storage_id(bag):
    meta = os.path.join(bag, 'metadata.yaml')
    if os.path.exists(meta):
        return yaml.safe_load(open(meta))['rosbag2_bagfile_information']['storage_identifier']
    return 'mcap' if any(f.endswith('.mcap') for f in os.listdir(bag)) else 'sqlite3'


def open_reader(bag, topics=None):
    r = rosbag2_py.SequentialReader()
    r.open(rosbag2_py.StorageOptions(uri=bag, storage_id=storage_id(bag)), rosbag2_py.ConverterOptions('', ''))
    if topics:
        r.set_filter(rosbag2_py.StorageFilter(topics=list(topics)))
    return r


def inventory(bag):
    info = rosbag2_py.Info().read_metadata(bag, storage_id(bag))
    dur = info.duration.nanoseconds * 1e-9 if hasattr(info.duration, 'nanoseconds') else info.duration.total_seconds()
    topics = []
    for t in info.topics_with_message_count:
        m = t.topic_metadata
        topics.append(
            {
                'topic': m.name,
                'type': m.type,
                'count': t.message_count,
                'kind': KINDS.get(m.type, 'other'),
                'rate_hz': round(t.message_count / dur, 2) if dur > 0 else None,
            }
        )
    topics.sort(key=lambda t: (t['kind'], t['topic']))
    return {'bag': os.path.abspath(bag), 'storage': storage_id(bag), 'duration_s': round(dur, 3), 'message_count': info.message_count, 'topics': topics}


def messages(bag, topics):
    """Yield (topic, msg, bag_time_s) for the given topics, deserialized with their own types."""
    r = open_reader(bag, topics)
    types = {t.name: get_message(t.type) for t in r.get_all_topics_and_types() if t.name in topics}
    while r.has_next():
        topic, data, t = r.read_next()
        yield topic, deserialize_message(data, types[topic]), t * 1e-9


def stamp(msg):
    s = msg.header.stamp if hasattr(msg, 'header') else getattr(msg, 'timestamp', None)
    return None if s is None else s.sec + s.nanosec * 1e-9
