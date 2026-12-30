class SessionResponse {
  final String userId;
  final String sessionId;
  final String accessToken;
  final DateTime expiresAt;

  SessionResponse({
    required this.userId,
    required this.sessionId,
    required this.accessToken,
    required this.expiresAt,
  });

  factory SessionResponse.fromJson(Map<String, dynamic> json) {
    return SessionResponse(
      userId: json['user_id'] as String,
      sessionId: json['session_id'] as String,
      accessToken: json['access_token'] as String,
      expiresAt: DateTime.parse(json['expires_at'] as String),
    );
  }
}

class DeviceRecord {
  final String id;
  final String name;
  final String platform;
  final String agentVersion;
  final String status;

  DeviceRecord({
    required this.id,
    required this.name,
    required this.platform,
    required this.agentVersion,
    required this.status,
  });

  factory DeviceRecord.fromJson(Map<String, dynamic> json) {
    return DeviceRecord(
      id: json['id'] as String,
      name: json['name'] as String,
      platform: json['platform'] as String,
      agentVersion: json['agent_version'] as String,
      status: json['status'] as String,
    );
  }
}

class TaskRecord {
  final String id;
  final String? deviceId;
  final String originalInstruction;
  final String status;
  final String? progressSummary;
  final DateTime createdAt;

  TaskRecord({
    required this.id,
    required this.deviceId,
    required this.originalInstruction,
    required this.status,
    required this.progressSummary,
    required this.createdAt,
  });

  factory TaskRecord.fromJson(Map<String, dynamic> json) {
    return TaskRecord(
      id: json['id'] as String,
      deviceId: json['device_id'] as String?,
      originalInstruction: json['original_instruction'] as String,
      status: json['status'] as String,
      progressSummary: json['progress_summary'] as String?,
      createdAt: DateTime.parse(json['created_at'] as String),
    );
  }
}

class TaskEventRecord {
  final String id;
  final String eventType;
  final int sequenceNo;
  final DateTime createdAt;

  TaskEventRecord({
    required this.id,
    required this.eventType,
    required this.sequenceNo,
    required this.createdAt,
  });

  factory TaskEventRecord.fromJson(Map<String, dynamic> json) {
    return TaskEventRecord(
      id: json['id'] as String,
      eventType: json['event_type'] as String,
      sequenceNo: (json['sequence_no'] as num).toInt(),
      createdAt: DateTime.parse(json['created_at'] as String),
    );
  }
}

class ApprovalRecord {
  final String id;
  final String taskId;
  final String actionId;
  final String actionSummary;
  final String actionDigest;
  final DateTime expiresAt;

  ApprovalRecord({
    required this.id,
    required this.taskId,
    required this.actionId,
    required this.actionSummary,
    required this.actionDigest,
    required this.expiresAt,
  });

  factory ApprovalRecord.fromJson(Map<String, dynamic> json) {
    return ApprovalRecord(
      id: json['id'] as String,
      taskId: json['task_id'] as String,
      actionId: json['action_id'] as String,
      actionSummary: json['action_summary'] as String,
      actionDigest: json['action_digest'] as String,
      expiresAt: DateTime.parse(json['expires_at'] as String),
    );
  }
}

class MessageRecord {
  final String id;
  final String role;
  final String content;
  final DateTime createdAt;

  MessageRecord({
    required this.id,
    required this.role,
    required this.content,
    required this.createdAt,
  });

  factory MessageRecord.fromJson(Map<String, dynamic> json) {
    return MessageRecord(
      id: json['id'] as String,
      role: json['role'] as String,
      content: json['content'] as String,
      createdAt: DateTime.parse(json['created_at'] as String),
    );
  }
}
